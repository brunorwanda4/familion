//! Entity modal lifecycle, family member role updates, and zero-login report magic link actions for `RootView`.

use std::str::FromStr;

use chrono::Utc;
use gpui_kit::{Context, Window};
use rust_decimal::Decimal;
use umuryango_core_domain::models::{FamilyRole, RecurringRule, TransactionType};
use uuid::Uuid;

use crate::RootView;
#[cfg(not(target_arch = "wasm32"))]
use crate::actions_auth_oauth::normalize_rw_phone_input;
use crate::state::{ActiveModal, EntityFormState};

#[cfg(not(target_arch = "wasm32"))]
use umuryango_api_client::{
    CreateLoanRequest, CreatePlanRequest, CreateProjectRequest, CreateWalletRequest,
};

impl RootView {
    pub fn open_modal(&mut self, modal: ActiveModal, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(modal, ActiveModal::AddProject) && !self.state.active_scope.is_family() {
            self.state.set_toast(
                umuryango_i18n::t(self.state.locale, "projects.family_scope_required"),
                true,
            );
            cx.notify();
            return;
        }
        if matches!(modal, ActiveModal::AddWallet) && !self.state.can_create_wallet() {
            self.state.set_toast(
                umuryango_i18n::t(self.state.locale, "wallets.admin_only_create_wallet"),
                true,
            );
            cx.notify();
            return;
        }
        let default_custodian = if !self.state.user_id.is_nil() {
            Some(self.state.user_id)
        } else {
            self.state.family_members.first().map(|m| m.user_id)
        };
        self.state.entity_form = EntityFormState {
            wallet_custodian_id: default_custodian,
            recurring_wallet_id: self
                .state
                .active_wallets()
                .first()
                .or_else(|| self.state.wallets.first())
                .map(|w| w.id),
            ..Default::default()
        };
        self.entity_modal_inputs.reset(window, cx);
        self.state.active_modal = Some(modal);
        cx.notify();
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.state.active_modal = None;
        cx.notify();
    }

    pub fn submit_entity_modal(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let Some(modal) = self.state.active_modal.clone() else {
            return;
        };
        let locale = self.state.locale;
        let form = self.state.entity_form.clone();
        let scope = self.state.active_scope;
        let primary = form.primary_text.trim().to_string();
        let secondary = opt_non_empty(&form.secondary_text);

        if matches!(modal, ActiveModal::AddRecurring) {
            if primary.is_empty() {
                self.state.set_toast(
                    umuryango_i18n::t(locale, "money_page.recurring_title_required"),
                    true,
                );
                cx.notify();
                return;
            }
            let Ok(amount) = parse_positive_amount(&form.amount_text) else {
                self.state
                    .set_toast(umuryango_i18n::t(locale, "errors.invalid_amount"), true);
                cx.notify();
                return;
            };
            let wallet_id = form
                .recurring_wallet_id
                .filter(|id| self.state.wallets.iter().any(|w| w.id == *id))
                .or_else(|| self.state.active_wallets().first().map(|w| w.id))
                .or_else(|| self.state.wallets.first().map(|w| w.id));
            let category = secondary.unwrap_or_else(|| {
                if form.recurring_tx_type == TransactionType::Income {
                    "Salary".to_string()
                } else {
                    "General".to_string()
                }
            });
            let now = Utc::now();
            let rule = RecurringRule {
                id: Uuid::new_v4(),
                scope,
                tx_type: form.recurring_tx_type,
                title: primary,
                amount,
                category,
                wallet_id,
                frequency: form.recurring_frequency,
                next_due_date: now.date_naive(),
                is_active: true,
                created_at: now,
                updated_at: now,
            };
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
                let repo = crate::db_facade::RecurringRepository::new(&db_lock);
                let _ = repo.save_recurring_rule(&rule);
            }
            self.state.recurring_rules.insert(0, rule);
            self.state.active_modal = None;
            self.state.set_toast(
                umuryango_i18n::t(locale, "money_page.recurring_created_toast"),
                false,
            );
            cx.notify();
            return;
        }

        #[cfg(not(target_arch = "wasm32"))]
        match modal {
            ActiveModal::AddWallet => {
                if !self.state.can_create_wallet() {
                    self.state.set_toast(
                        umuryango_i18n::t(locale, "wallets.admin_only_create_wallet"),
                        true,
                    );
                    cx.notify();
                    return;
                }
                if primary.is_empty() {
                    self.state.set_toast(
                        umuryango_i18n::t(locale, "wallets.wallet_name_required"),
                        true,
                    );
                    cx.notify();
                    return;
                }
                let custodian_id = if scope.is_family() {
                    Some(form.wallet_custodian_id.unwrap_or(self.state.user_id))
                } else {
                    Some(self.state.user_id)
                };
                let req = CreateWalletRequest {
                    name: primary,
                    channel: form.wallet_channel,
                    currency: "RWF".to_string(),
                    account_number: secondary,
                    custodian_id,
                    scope: scope.as_str().to_string(),
                    family_id: scope.family_id(),
                };
                let client = self.api.client.clone();
                self.state.is_busy = true;
                cx.notify();
                let fut = self
                    .api
                    .run(async move { client.create_wallet(&req).await });
                cx.spawn(async move |this, cx| {
                    let res = fut.await;
                    let _ = this.update(cx, |this, cx| {
                        this.state.is_busy = false;
                        match res {
                            Ok(created_wallet) => {
                                let created_id = created_wallet.id;
                                if let Some(slot) =
                                    this.state.wallets.iter_mut().find(|w| w.id == created_id)
                                {
                                    *slot = created_wallet.clone();
                                } else {
                                    this.state.wallets.push(created_wallet.clone());
                                }
                                this.state.wallets.sort_by_key(|w| w.name.to_lowercase());
                                if let Some(db_lock) = this.db.as_ref().and_then(|d| d.lock().ok())
                                {
                                    let repo = crate::db_facade::CacheRepository::new(&db_lock);
                                    let _ = repo.upsert_wallet(&created_wallet);
                                }
                                if this.state.show_quick_entry {
                                    this.quick_entry_form.source_wallet_id = Some(created_id);
                                }
                                this.state.active_modal = None;
                                this.state.set_toast(
                                    umuryango_i18n::t(locale, "wallets.wallet_created"),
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
            ActiveModal::AddProject => {
                let Some(family_id) = scope.family_id() else {
                    self.state.set_toast(
                        umuryango_i18n::t(locale, "projects.family_scope_required"),
                        true,
                    );
                    cx.notify();
                    return;
                };
                if primary.is_empty() {
                    self.state
                        .set_toast(umuryango_i18n::t(locale, "projects.name_required"), true);
                    cx.notify();
                    return;
                }
                let Ok(target_amount) = parse_positive_amount(&form.amount_text) else {
                    self.state
                        .set_toast(umuryango_i18n::t(locale, "errors.invalid_amount"), true);
                    cx.notify();
                    return;
                };
                let req = CreateProjectRequest {
                    family_id,
                    name: primary,
                    description: secondary,
                    target_amount,
                    start_date: None,
                    target_end_date: None,
                };
                let client = self.api.client.clone();
                self.run_modal_mutation(
                    "projects.project_created",
                    self.api
                        .run(async move { client.create_project(&req).await.map(|_| ()) }),
                    cx,
                );
            }
            ActiveModal::AddLoan => {
                if primary.is_empty() {
                    self.state.set_toast(
                        umuryango_i18n::t(locale, "loans.counterparty_required"),
                        true,
                    );
                    cx.notify();
                    return;
                }
                let Ok(principal_amount) = parse_positive_amount(&form.amount_text) else {
                    self.state
                        .set_toast(umuryango_i18n::t(locale, "errors.invalid_amount"), true);
                    cx.notify();
                    return;
                };
                let req = CreateLoanRequest {
                    scope: scope.as_str().to_string(),
                    family_id: scope.family_id(),
                    counterparty_name: primary,
                    principal_amount,
                    interest_rate: None,
                    due_date: None,
                    direction: form.loan_direction,
                    notes: secondary,
                };
                let client = self.api.client.clone();
                self.run_modal_mutation(
                    "loans.loan_created",
                    self.api
                        .run(async move { client.create_loan(&req).await.map(|_| ()) }),
                    cx,
                );
            }
            ActiveModal::RepayLoan { loan_id, .. } => {
                let Ok(amount) = parse_positive_amount(&form.amount_text) else {
                    self.state
                        .set_toast(umuryango_i18n::t(locale, "errors.invalid_amount"), true);
                    cx.notify();
                    return;
                };
                let client = self.api.client.clone();
                self.run_modal_mutation(
                    "loans.repayment_recorded",
                    self.api
                        .run(async move { client.repay_loan(loan_id, amount).await.map(|_| ()) }),
                    cx,
                );
            }
            ActiveModal::AddPlan => {
                if primary.is_empty() {
                    self.state.set_toast(
                        umuryango_i18n::t(locale, "future_plans.title_required"),
                        true,
                    );
                    cx.notify();
                    return;
                }
                let Ok(estimated_cost) = parse_positive_amount(&form.amount_text) else {
                    self.state
                        .set_toast(umuryango_i18n::t(locale, "errors.invalid_amount"), true);
                    cx.notify();
                    return;
                };
                let req = CreatePlanRequest {
                    scope: scope.as_str().to_string(),
                    family_id: scope.family_id(),
                    title: primary,
                    description: secondary,
                    estimated_cost,
                    target_date: None,
                };
                let client = self.api.client.clone();
                self.run_modal_mutation(
                    "future_plans.plan_created",
                    self.api
                        .run(async move { client.create_plan(&req).await.map(|_| ()) }),
                    cx,
                );
            }
            ActiveModal::AllocatePlan { plan_id, .. } => {
                let Ok(amount) = parse_positive_amount(&form.amount_text) else {
                    self.state
                        .set_toast(umuryango_i18n::t(locale, "errors.invalid_amount"), true);
                    cx.notify();
                    return;
                };
                let client = self.api.client.clone();
                self.run_modal_mutation(
                    "future_plans.funds_allocated",
                    self.api.run(
                        async move { client.allocate_plan(plan_id, amount).await.map(|_| ()) },
                    ),
                    cx,
                );
            }
            ActiveModal::InviteMember => {
                let Some(family_id) = scope.family_id() else {
                    self.state.set_toast(
                        umuryango_i18n::t(locale, "members.no_family_selected"),
                        true,
                    );
                    cx.notify();
                    return;
                };
                let phone = match normalize_rw_phone_input(&primary) {
                    Ok(p) => p,
                    Err("auth.phone_required") => {
                        self.state
                            .set_toast(umuryango_i18n::t(locale, "members.phone_required"), true);
                        cx.notify();
                        return;
                    }
                    Err(key) => {
                        self.state.set_toast(umuryango_i18n::t(locale, key), true);
                        cx.notify();
                        return;
                    }
                };
                let client = self.api.client.clone();
                self.run_modal_mutation(
                    "members.invite_sent",
                    self.api.run(async move {
                        client
                            .invite_family_member(family_id, &phone, FamilyRole::Member)
                            .await
                    }),
                    cx,
                );
            }
            ActiveModal::AddRecurring => unreachable!("handled above"),
        }

        #[cfg(target_arch = "wasm32")]
        {
            let _ = (modal, primary, secondary, scope, form);
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn run_modal_mutation<F>(&mut self, success_key: &'static str, fut: F, cx: &mut Context<Self>)
    where
        F: std::future::Future<Output = Result<(), umuryango_api_client::ApiClientError>>
            + Send
            + 'static,
    {
        let locale = self.state.locale;
        self.state.is_busy = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |this, cx| {
                this.state.is_busy = false;
                match res {
                    Ok(()) => {
                        this.state.active_modal = None;
                        this.state
                            .set_toast(umuryango_i18n::t(locale, success_key), false);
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

    pub fn handle_update_member_role(
        &mut self,
        member_id: Uuid,
        next_role: FamilyRole,
        cx: &mut Context<Self>,
    ) {
        let locale = self.state.locale;
        let Some(family_id) = self.state.active_scope.family_id() else {
            return;
        };

        #[cfg(not(target_arch = "wasm32"))]
        {
            let client = self.api.client.clone();
            let fut = self.api.run(async move {
                client
                    .update_member_role(family_id, member_id, next_role)
                    .await
            });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| match res {
                    Ok(()) => {
                        this.state
                            .set_toast(umuryango_i18n::t(locale, "members.role_updated"), false);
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
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (family_id, member_id, next_role);
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    pub fn handle_create_magic_link(&mut self, cx: &mut Context<Self>) {
        let locale = self.state.locale;
        let Some(family_id) = self.state.active_scope.family_id() else {
            self.state.set_toast(
                umuryango_i18n::t(locale, "report.family_required_for_link"),
                true,
            );
            cx.notify();
            return;
        };

        #[cfg(not(target_arch = "wasm32"))]
        {
            let client = self.api.client.clone();
            let fut = self
                .api
                .run(async move { client.create_share_link(family_id, locale, 7).await });

            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| match res {
                    Ok(link) => {
                        let feedback = umuryango_i18n::t(locale, "report.link_copied");
                        this.copy_to_clipboard(link.share_url, feedback, cx);
                    }
                    Err(err) => {
                        if err.is_unauthorized() {
                            this.handle_session_expired(cx);
                            return;
                        }
                        this.state.set_toast(err.user_message(locale), true);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = family_id;
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }
}

fn opt_non_empty(s: &str) -> Option<String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn parse_positive_amount(raw: &str) -> Result<Decimal, ()> {
    let cleaned = raw.trim().replace([',', ' '], "");
    let dec = Decimal::from_str(&cleaned).map_err(|_| ())?;
    if dec > Decimal::ZERO {
        Ok(dec)
    } else {
        Err(())
    }
}
