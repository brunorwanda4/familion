//! Onboarding invite acceptance, invite-code join requests, and Head approval/decline actions.

use gpui_kit::Context;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_api_client::JoinFamilyRequest;
use umuryango_core_domain::models::FamilyRelationship;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::models::FamilyWithRole;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::scope::LedgerScope;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_i18n::{Translator, terms};
use uuid::Uuid;

use crate::RootView;
#[cfg(not(target_arch = "wasm32"))]
use crate::state::{OnboardingStep, Screen, SettingsSubpage};

impl RootView {
    pub fn set_onboarding_invite_role(
        &mut self,
        invite_id: Uuid,
        role: FamilyRelationship,
        cx: &mut Context<Self>,
    ) {
        self.state.onboarding_invite_roles.insert(invite_id, role);
        cx.notify();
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

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.join_family_request_async(
                JoinFamilyRequest {
                    invite_code: Some(code),
                    invite_id: None,
                    display_name: None,
                    role: None,
                    relationship_role: Some(selected_rel.slug().to_string()),
                },
                None,
                cx,
            );
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = selected_rel;
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    pub fn handle_accept_invite(&mut self, invite_id: Uuid, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let allowed_roles = FamilyRelationship::for_gender(&self.state.user_gender);
        let Some(selected_rel) = self
            .state
            .onboarding_invite_roles
            .get(&invite_id)
            .copied()
            .filter(|rel| allowed_roles.contains(rel))
        else {
            self.state
                .set_toast(umuryango_i18n::t(locale, "onboarding.role_required"), true);
            cx.notify();
            return;
        };

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.join_family_request_async(
                JoinFamilyRequest {
                    invite_code: None,
                    invite_id: Some(invite_id),
                    display_name: None,
                    role: None,
                    relationship_role: Some(selected_rel.slug().to_string()),
                },
                Some(invite_id),
                cx,
            );
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = selected_rel;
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
        let rel_role = req.relationship_role.clone();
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
                        let from_settings = this.state.current_screen == Screen::Settings;
                        if let Some(inv_id) = accepted_invite_id {
                            this.state.pending_invites.retain(|i| i.id != inv_id);
                            this.state.onboarding_invite_roles.remove(&inv_id);
                        }
                        this.state.onboarding_join_code.clear();
                        this.state.onboarding_family_role = None;
                        this.state.pending_onboarding_inputs_clear = true;

                        if joined.status == "requested" {
                            if from_settings {
                                this.state.current_screen = Screen::Settings;
                                this.state.settings_subpage = SettingsSubpage::Family;
                                if !this.state.families.is_empty() {
                                    this.state.settings_family_setup_open = false;
                                }
                            } else {
                                this.state.onboarding_step = OnboardingStep::Choose;
                            }
                            this.persist_navigation();
                            this.state.set_toast(
                                umuryango_i18n::t_args(
                                    locale,
                                    "onboarding.join_request_sent",
                                    &[("family_name", &joined.family_name)],
                                ),
                                false,
                            );
                            cx.notify();
                            this.refresh_active_scope(cx);
                        } else {
                            let fam = joined.family;
                            if !this.state.families.iter().any(|f| f.id == joined.family_id) {
                                this.state.families.push(FamilyWithRole {
                                    id: fam.id,
                                    name: fam.name.clone(),
                                    description: fam.description.clone(),
                                    currency: fam.currency.clone(),
                                    role: joined.role,
                                    relationship_role: rel_role,
                                    invite_code: fam.invite_code.clone(),
                                    created_by: Some(fam.created_by),
                                    joined_at: fam.created_at,
                                });
                            }
                            let db_lock = this.db.as_ref().and_then(|d| d.lock().ok());
                            this.state.switch_scope(
                                LedgerScope::Family {
                                    family_id: joined.family_id,
                                },
                                Some(joined.family_name),
                                fam.invite_code,
                                joined.role,
                                db_lock.as_deref(),
                            );
                            drop(db_lock);
                            if from_settings {
                                this.state.current_screen = Screen::Settings;
                                this.state.settings_subpage = SettingsSubpage::Family;
                                this.state.settings_family_id = Some(joined.family_id);
                                this.state.settings_family_setup_open = false;
                                this.state.settings_inputs_dirty = true;
                                this.state.set_toast(
                                    umuryango_i18n::t(locale, "onboarding.joined_family_success"),
                                    false,
                                );
                            } else {
                                this.state.onboarding_step = OnboardingStep::Choose;
                                this.state.current_screen = Screen::Dashboard;
                                this.state.set_toast(
                                    Translator::t(locale, terms::CONTINUE_TO_DASHBOARD, None),
                                    false,
                                );
                            }
                            this.persist_navigation();
                            cx.notify();
                            if from_settings {
                                this.refresh_settings_family_members(cx);
                            }
                            this.refresh_active_scope(cx);
                        }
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

    pub fn handle_accept_join_request(
        &mut self,
        family_id: Uuid,
        request_id: Uuid,
        cx: &mut Context<Self>,
    ) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        #[cfg(not(target_arch = "wasm32"))]
        let requester_name = self
            .state
            .family_join_requests
            .iter()
            .chain(self.state.settings_family_join_requests.iter())
            .find(|r| r.id == request_id)
            .map(|r| r.full_name.clone())
            .unwrap_or_default();

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();
            let client = self.api.client.clone();
            let fut = self
                .api
                .run(async move { client.accept_join_request(family_id, request_id).await });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(()) => {
                            this.state
                                .family_join_requests
                                .retain(|r| r.id != request_id);
                            this.state
                                .settings_family_join_requests
                                .retain(|r| r.id != request_id);
                            this.state.set_toast(
                                umuryango_i18n::t_args(
                                    locale,
                                    "members.request_accepted_toast",
                                    &[("name", &requester_name)],
                                ),
                                false,
                            );
                            this.refresh_active_scope(cx);
                            this.refresh_settings_family_members(cx);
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
            let _ = (family_id, request_id);
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    pub fn handle_decline_join_request(
        &mut self,
        family_id: Uuid,
        request_id: Uuid,
        cx: &mut Context<Self>,
    ) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        #[cfg(not(target_arch = "wasm32"))]
        let requester_name = self
            .state
            .family_join_requests
            .iter()
            .chain(self.state.settings_family_join_requests.iter())
            .find(|r| r.id == request_id)
            .map(|r| r.full_name.clone())
            .unwrap_or_default();

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();
            let client = self.api.client.clone();
            let fut = self
                .api
                .run(async move { client.decline_join_request(family_id, request_id).await });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(()) => {
                            this.state
                                .family_join_requests
                                .retain(|r| r.id != request_id);
                            this.state
                                .settings_family_join_requests
                                .retain(|r| r.id != request_id);
                            this.state.set_toast(
                                umuryango_i18n::t_args(
                                    locale,
                                    "members.request_declined_toast",
                                    &[("name", &requester_name)],
                                ),
                                false,
                            );
                            this.refresh_active_scope(cx);
                            this.refresh_settings_family_members(cx);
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
            let _ = (family_id, request_id);
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }
}
