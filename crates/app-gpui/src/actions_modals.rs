//! Entity modal lifecycle, family member role updates, and zero-login report magic link actions for `RootView`.

use std::str::FromStr;

use chrono::{Datelike, Utc};
use gpui_kit::{Context, Window};
use rust_decimal::Decimal;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::SyncStatus;
use umuryango_core_domain::models::{
    CategoryKind, FamilyRole, ProjectItemKind, RecurringRule, TransactionType,
};
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::models::{FuturePlan, Loan, LoanStatus, Wallet};
use uuid::Uuid;

use crate::RootView;
#[cfg(not(target_arch = "wasm32"))]
use crate::actions_auth_oauth::normalize_rw_phone_input;
use crate::components::quick_entry::QuickEntryDialog;
use crate::components::recurring_form::compute_recurring_next_due_date;
#[cfg(not(target_arch = "wasm32"))]
use crate::db_facade::CacheRepository;
use crate::state::{
    ActiveModal, AuthViewMode, EntityFormState, OnboardingStep, ProjectsFilter, Screen,
};

#[cfg(not(target_arch = "wasm32"))]
use umuryango_api_client::{CreateLoanRequest, CreatePlanRequest, CreateWalletRequest};

impl RootView {
    pub fn open_modal(&mut self, modal: ActiveModal, window: &mut Window, cx: &mut Context<Self>) {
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
        let default_project_kind = match self.state.projects_filter {
            ProjectsFilter::Events => ProjectItemKind::Event,
            ProjectsFilter::Tasks => ProjectItemKind::Task,
            ProjectsFilter::All | ProjectsFilter::Savings => ProjectItemKind::Savings,
        };
        let default_connect_savings = default_project_kind == ProjectItemKind::Savings;
        let today = Utc::now().date_naive();
        let default_recurring_category =
            QuickEntryDialog::categories_for_kind(&self.state, CategoryKind::Income)
                .into_iter()
                .next()
                .unwrap_or_default();

        self.state.entity_form = EntityFormState {
            project_kind: default_project_kind,
            project_connect_savings: default_connect_savings,
            wallet_custodian_id: default_custodian,
            recurring_wallet_id: self
                .state
                .active_wallets()
                .first()
                .or_else(|| self.state.wallets.first())
                .map(|w| w.id),
            recurring_category: default_recurring_category,
            recurring_weekday: today.weekday().num_days_from_monday(),
            recurring_month_day: today.day(),
            recurring_yearly_month: today.month(),
            recurring_yearly_day: today.day(),
            recurring_date_picker_open: false,
            ..Default::default()
        };
        self.entity_modal_inputs.reset(window, cx);
        self.state.active_modal = Some(modal);
        cx.notify();
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.state.active_modal = None;
        self.state.entity_form.project_date_picker_open = false;
        self.state.entity_form.recurring_date_picker_open = false;
        cx.notify();
    }

    pub fn has_android_back_target(&self) -> bool {
        if self.state.updater.status.is_mandatory() {
            return false;
        }
        self.state.show_command_palette
            || self.state.show_quick_entry
            || self.state.active_modal.is_some()
            || self.state.user_menu_open
            || self.state.families_menu_open
            || self.state.period_menu_open
            || self.state.money_filter_menu_open
            || self.state.report_period_menu_open
            || self.state.report_export_menu_open
            || self.state.report_share_dialog_open
            || (self.is_mobile_viewport && self.state.sidebar_open)
            || self.state.current_screen == Screen::Terms
            || self.state.current_screen == Screen::Notifications
            || self.state.current_screen == Screen::Settings
            || (self.state.current_screen == Screen::Auth
                && self.state.auth_view_mode != AuthViewMode::Welcome)
            || (self.state.current_screen == Screen::Onboarding
                && matches!(
                    self.state.onboarding_step,
                    OnboardingStep::CreateFamily | OnboardingStep::JoinFamily
                ))
            || !matches!(
                self.state.current_screen,
                Screen::Dashboard | Screen::Auth | Screen::Onboarding
            )
    }

    pub fn handle_android_back(&mut self, cx: &mut Context<Self>) {
        if self.state.updater.status.is_mandatory() {
            return;
        }
        if self.state.show_command_palette {
            self.state.show_command_palette = false;
            cx.notify();
            return;
        }
        if self.state.show_quick_entry {
            self.state.show_quick_entry = false;
            cx.notify();
            return;
        }
        if self.state.active_modal.is_some() {
            self.close_modal(cx);
            return;
        }
        if self.state.report_share_dialog_open {
            self.state.report_share_dialog_open = false;
            cx.notify();
            return;
        }
        if self.state.user_menu_open
            || self.state.families_menu_open
            || self.state.period_menu_open
            || self.state.money_filter_menu_open
            || self.state.report_period_menu_open
            || self.state.report_export_menu_open
        {
            self.state.user_menu_open = false;
            self.state.families_menu_open = false;
            self.state.period_menu_open = false;
            self.state.money_filter_menu_open = false;
            self.state.report_period_menu_open = false;
            self.state.report_export_menu_open = false;
            cx.notify();
            return;
        }
        if self.is_mobile_viewport && self.state.sidebar_open {
            self.state.sidebar_open = false;
            cx.notify();
            return;
        }
        match self.state.current_screen {
            Screen::Terms => self.close_terms_screen(cx),
            Screen::Notifications => {
                let target = self.state.close_notifications_screen();
                self.select_screen(target, cx);
            }
            Screen::Members if self.state.selected_member_id.is_some() => {
                self.close_member_detail(cx);
            }
            Screen::Settings => self.settings_go_back(cx),
            Screen::Auth if self.state.auth_view_mode != AuthViewMode::Welcome => {
                self.set_auth_view_mode(AuthViewMode::Welcome, cx);
            }
            Screen::Onboarding
                if matches!(
                    self.state.onboarding_step,
                    OnboardingStep::CreateFamily | OnboardingStep::JoinFamily
                ) =>
            {
                self.state.onboarding_step = OnboardingStep::Choose;
                self.persist_navigation();
                cx.notify();
            }
            screen
                if !matches!(
                    screen,
                    Screen::Dashboard | Screen::Auth | Screen::Onboarding
                ) =>
            {
                self.select_screen(Screen::Dashboard, cx);
            }
            _ => {}
        }
    }

    #[cfg(all(target_os = "android", feature = "native"))]
    pub(crate) fn spawn_android_ui_listener(&self, cx: &mut Context<Self>) -> gpui_kit::Task<()> {
        let mut rx = crate::safe_area::platform::install_android_ui_channel();
        let mut notif_rx = crate::notifications_native::install_android_notification_channel();
        cx.spawn(async move |this, cx| {
            loop {
                tokio::select! {
                    maybe_signal = rx.recv() => {
                        let Some(signal) = maybe_signal else { break; };
                        let keep_going = this
                            .update(cx, |this, cx| match signal {
                                crate::safe_area::AndroidUiSignal::Back => {
                                    this.handle_android_back(cx);
                                }
                                crate::safe_area::AndroidUiSignal::InsetsChanged => {
                                    let insets = crate::safe_area::platform::query_system_window_insets();
                                    this.state.update_safe_area(insets);
                                    cx.notify();
                                }
                            })
                            .is_ok();
                        if !keep_going {
                            break;
                        }
                    }
                    maybe_notif = notif_rx.recv() => {
                        let Some(signal) = maybe_notif else { break; };
                        let keep_going = this
                            .update(cx, |this, cx| {
                                this.handle_android_notification_signal(signal, cx);
                            })
                            .is_ok();
                        if !keep_going {
                            break;
                        }
                    }
                }
            }
        })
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

        match modal {
            ActiveModal::AddProject => {
                self.submit_create_project_modal(cx);
                return;
            }
            ActiveModal::AllocateProject { project_id, .. } => {
                self.submit_allocate_project_modal(project_id, cx);
                return;
            }
            ActiveModal::AddRecurring => {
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
                let category = opt_non_empty(&form.recurring_category).unwrap_or_else(|| {
                    if form.recurring_tx_type == TransactionType::Income {
                        "Salary".to_string()
                    } else {
                        "General".to_string()
                    }
                });
                let now = Utc::now();
                let next_due_date = compute_recurring_next_due_date(
                    now.date_naive(),
                    form.recurring_frequency,
                    form.recurring_weekday,
                    form.recurring_month_day,
                    form.recurring_yearly_month,
                    form.recurring_yearly_day,
                );
                let rule = RecurringRule {
                    id: Uuid::new_v4(),
                    scope,
                    tx_type: form.recurring_tx_type,
                    title: primary,
                    amount,
                    category,
                    wallet_id,
                    frequency: form.recurring_frequency,
                    next_due_date,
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
                self.sync_android_local_reminders();
                self.state.active_modal = None;
                self.state.entity_form.recurring_date_picker_open = false;
                self.state.set_toast(
                    umuryango_i18n::t(locale, "money_page.recurring_created_toast"),
                    false,
                );
                cx.notify();
                return;
            }
            _ => {}
        }

        #[cfg(not(target_arch = "wasm32"))]
        let is_offline_now =
            self.state.auth_token.is_none() || self.state.sync_status == SyncStatus::Offline;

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
                let now = Utc::now();
                let draft_wallet = Wallet {
                    id: Uuid::new_v4(),
                    scope,
                    channel: form.wallet_channel,
                    name: primary.clone(),
                    account_number: secondary.clone(),
                    currency: "RWF".to_string(),
                    balance: Decimal::ZERO,
                    custodian_id,
                    is_active: true,
                    created_at: now,
                    updated_at: now,
                };
                if is_offline_now {
                    self.apply_create_wallet_offline(draft_wallet, cx);
                    return;
                }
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
                                this.insert_and_persist_wallet(&created_wallet);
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
                                if err.is_network_error() {
                                    this.state.sync_status = SyncStatus::Offline;
                                    this.apply_create_wallet_offline(draft_wallet, cx);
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
                let now = Utc::now();
                let draft_loan = Loan {
                    id: Uuid::new_v4(),
                    scope,
                    counterparty_name: primary.clone(),
                    principal_amount,
                    balance_remaining: principal_amount,
                    interest_rate: Decimal::ZERO,
                    due_date: None,
                    direction: form.loan_direction,
                    status: LoanStatus::Active,
                    notes: secondary.clone(),
                    created_at: now,
                    updated_at: now,
                };
                if is_offline_now {
                    self.apply_create_loan_offline(draft_loan, cx);
                    return;
                }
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
                self.state.is_busy = true;
                cx.notify();
                let fut = self.api.run(async move { client.create_loan(&req).await });
                cx.spawn(async move |this, cx| {
                    let res = fut.await;
                    let _ = this.update(cx, |this, cx| {
                        this.state.is_busy = false;
                        match res {
                            Ok(loan) => {
                                this.state.loans.insert(0, loan.clone());
                                if let Some(db_lock) = this.db.as_ref().and_then(|d| d.lock().ok())
                                {
                                    let _ = CacheRepository::new(&db_lock).save_loan(&loan);
                                }
                                this.sync_android_local_reminders();
                                this.state.active_modal = None;
                                this.state.set_toast(
                                    umuryango_i18n::t(locale, "loans.loan_created"),
                                    false,
                                );
                                cx.notify();
                                this.refresh_active_scope(cx);
                            }
                            Err(err) if err.is_unauthorized() => this.handle_session_expired(cx),
                            Err(err) if err.is_network_error() => {
                                this.state.sync_status = SyncStatus::Offline;
                                this.apply_create_loan_offline(draft_loan, cx);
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
            ActiveModal::RepayLoan { loan_id, .. } => {
                let Ok(amount) = parse_positive_amount(&form.amount_text) else {
                    self.state
                        .set_toast(umuryango_i18n::t(locale, "errors.invalid_amount"), true);
                    cx.notify();
                    return;
                };
                if is_offline_now {
                    self.apply_repay_loan_offline(loan_id, amount, cx);
                    return;
                }
                let client = self.api.client.clone();
                self.state.is_busy = true;
                cx.notify();
                let fut = self
                    .api
                    .run(async move { client.repay_loan(loan_id, amount).await });
                cx.spawn(async move |this, cx| {
                    let res = fut.await;
                    let _ = this.update(cx, |this, cx| {
                        this.state.is_busy = false;
                        match res {
                            Ok(_) => {
                                this.state.active_modal = None;
                                this.state.set_toast(
                                    umuryango_i18n::t(locale, "loans.repayment_recorded"),
                                    false,
                                );
                                cx.notify();
                                this.refresh_active_scope(cx);
                            }
                            Err(err) if err.is_unauthorized() => this.handle_session_expired(cx),
                            Err(err) if err.is_network_error() => {
                                this.state.sync_status = SyncStatus::Offline;
                                this.apply_repay_loan_offline(loan_id, amount, cx);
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
                let now = Utc::now();
                let draft_plan = FuturePlan {
                    id: Uuid::new_v4(),
                    scope,
                    title: primary.clone(),
                    description: secondary.clone(),
                    estimated_cost,
                    target_date: None,
                    is_achieved: false,
                    created_at: now,
                    updated_at: now,
                };
                if is_offline_now {
                    self.apply_create_plan_offline(draft_plan, cx);
                    return;
                }
                let req = CreatePlanRequest {
                    scope: scope.as_str().to_string(),
                    family_id: scope.family_id(),
                    title: primary,
                    description: secondary,
                    estimated_cost,
                    target_date: None,
                };
                let client = self.api.client.clone();
                self.state.is_busy = true;
                cx.notify();
                let fut = self.api.run(async move { client.create_plan(&req).await });
                cx.spawn(async move |this, cx| {
                    let res = fut.await;
                    let _ = this.update(cx, |this, cx| {
                        this.state.is_busy = false;
                        match res {
                            Ok(plan) => {
                                this.state.future_plans.insert(0, plan.clone());
                                if let Some(db_lock) = this.db.as_ref().and_then(|d| d.lock().ok())
                                {
                                    let _ = CacheRepository::new(&db_lock).save_future_plan(&plan);
                                }
                                this.state.active_modal = None;
                                this.state.set_toast(
                                    umuryango_i18n::t(locale, "future_plans.plan_created"),
                                    false,
                                );
                                cx.notify();
                                this.refresh_active_scope(cx);
                            }
                            Err(err) if err.is_unauthorized() => this.handle_session_expired(cx),
                            Err(err) if err.is_network_error() => {
                                this.state.sync_status = SyncStatus::Offline;
                                this.apply_create_plan_offline(draft_plan, cx);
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
            ActiveModal::AllocatePlan { plan_id, .. } => {
                let Ok(amount) = parse_positive_amount(&form.amount_text) else {
                    self.state
                        .set_toast(umuryango_i18n::t(locale, "errors.invalid_amount"), true);
                    cx.notify();
                    return;
                };
                if is_offline_now {
                    self.apply_allocate_plan_offline(plan_id, amount, cx);
                    return;
                }
                let client = self.api.client.clone();
                self.state.is_busy = true;
                cx.notify();
                let fut = self
                    .api
                    .run(async move { client.allocate_plan(plan_id, amount).await });
                cx.spawn(async move |this, cx| {
                    let res = fut.await;
                    let _ = this.update(cx, |this, cx| {
                        this.state.is_busy = false;
                        match res {
                            Ok(_) => {
                                this.state.active_modal = None;
                                this.state.set_toast(
                                    umuryango_i18n::t(locale, "future_plans.funds_allocated"),
                                    false,
                                );
                                cx.notify();
                                this.refresh_active_scope(cx);
                            }
                            Err(err) if err.is_unauthorized() => this.handle_session_expired(cx),
                            Err(err) if err.is_network_error() => {
                                this.state.sync_status = SyncStatus::Offline;
                                this.apply_allocate_plan_offline(plan_id, amount, cx);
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
            ActiveModal::AddProject
            | ActiveModal::AllocateProject { .. }
            | ActiveModal::AddRecurring => {
                unreachable!("handled above")
            }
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
                        if err.is_network_error() {
                            this.state.sync_status = SyncStatus::Offline;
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
