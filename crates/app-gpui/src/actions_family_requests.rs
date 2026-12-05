//! Onboarding invite acceptance, invite-code join requests, and Head approval/decline actions.

use gpui_kit::Context;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_api_client::JoinFamilyRequest;
use umuryango_core_domain::models::FamilyRelationship;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::scope::LedgerScope;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_i18n::{Translator, terms};
use uuid::Uuid;

use crate::RootView;
#[cfg(not(target_arch = "wasm32"))]
use crate::state::{OnboardingStep, Screen};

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
                            this.state.onboarding_invite_roles.remove(&inv_id);
                        }
                        if joined.status == "requested" {
                            this.state.onboarding_step = OnboardingStep::Choose;
                            this.state.onboarding_join_code.clear();
                            this.state.onboarding_family_role = None;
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
                            this.state.onboarding_family_role = None;
                            this.state.current_screen = Screen::Dashboard;
                            this.persist_navigation();
                            this.state.set_toast(
                                Translator::t(locale, terms::CONTINUE_TO_DASHBOARD, None),
                                false,
                            );
                            cx.notify();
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
