//! Ledger mutation actions for `RootView`: Quick Entry transactions,
//! wallets, projects, loans, repayments, future plans, allocations,
//! member invites/roles, and zero-login report magic links.

use std::str::FromStr;

use gpui_kit::{Context, Window};
use rust_decimal::Decimal;
use umuryango_core_domain::DomainError;
use umuryango_core_domain::ledger::LedgerValidator;
use umuryango_core_domain::models::{CategoryKind, FamilyRole, Transaction, TransactionType};
use uuid::Uuid;

use crate::RootView;
use crate::components::quick_entry::{QuickEntryDialog, QuickEntryMode};
#[cfg(not(target_arch = "wasm32"))]
use crate::db_facade::{CacheRepository, SyncMutation, SyncQueueRepository};
use crate::screens::dashboard::metrics::DashboardPeriod;
use crate::state::{ActiveModal, EntityFormState};

#[cfg(not(target_arch = "wasm32"))]
use umuryango_api_client::{
    CreateLoanRequest, CreatePlanRequest, CreateProjectRequest, CreateTransactionRequest,
    CreateWalletRequest, UpdateTransactionRequest,
};

impl RootView {
    pub fn set_dashboard_period(&mut self, period: DashboardPeriod, cx: &mut Context<Self>) {
        if self.state.dashboard_period != Some(period) {
            self.state.dashboard_period = Some(period);
            cx.notify();
        }
    }

    pub fn open_quick_handover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_quick_entry(window, cx);
        if self.state.active_scope.is_family() {
            self.quick_entry_form.locked_mode = true;
            self.set_quick_entry_mode_with_window(QuickEntryMode::Handover, window, cx);
        }
    }

    pub fn open_money_entry(
        &mut self,
        mode: QuickEntryMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_quick_entry(window, cx);
        self.quick_entry_form.locked_mode = true;
        self.set_quick_entry_mode_with_window(mode, window, cx);
    }

    pub fn open_quick_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quick_entry_form.editing_tx_id = None;
        self.quick_entry_form.locked_mode = false;
        let valid_src = self
            .quick_entry_form
            .source_wallet_id
            .is_some_and(|id| self.state.active_wallets().iter().any(|w| w.id == id));
        if !valid_src {
            self.quick_entry_form.source_wallet_id =
                self.state.active_wallets().first().map(|w| w.id);
        }
        let valid_dst = self
            .quick_entry_form
            .destination_wallet_id
            .is_some_and(|id| self.state.active_wallets().iter().any(|w| w.id == id));
        if !valid_dst {
            self.quick_entry_form.destination_wallet_id =
                self.state.active_wallets().get(1).map(|w| w.id);
        }
        if self.quick_entry_form.authorized_by.is_none() {
            self.quick_entry_form.authorized_by = if !self.state.user_id.is_nil() {
                Some(self.state.user_id)
            } else {
                self.state.family_members.first().map(|m| m.user_id)
            };
        }

        self.sync_quick_entry_category_for_mode(self.quick_entry_form.mode);
        self.quick_entry_form.amount_input.clear();
        self.quick_entry_form.description.clear();
        self.quick_entry_form.paid_to.clear();
        self.quick_entry_inputs.reset(window, cx);
        self.sync_quick_entry_placeholder(window, cx);
        self.state.show_quick_entry = true;
        cx.notify();
    }

    pub fn open_edit_money_entry(
        &mut self,
        tx_id: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tx) = self
            .state
            .transactions
            .iter()
            .find(|t| t.id == tx_id)
            .cloned()
        else {
            return;
        };
        if !self.state.is_own_transaction(&tx) {
            self.state.set_toast(
                umuryango_i18n::t(self.state.locale, "money_page.only_own_entry_error"),
                true,
            );
            cx.notify();
            return;
        }
        let mode = match tx.tx_type {
            TransactionType::Income => QuickEntryMode::Income,
            TransactionType::Expense => QuickEntryMode::Expense,
            TransactionType::Handover => return,
        };
        let amt_str = tx.amount.normalize().to_string();
        let desc_str = tx.description.clone().unwrap_or_default();
        let paid_str = tx.paid_to.clone().unwrap_or_default();

        self.quick_entry_form.editing_tx_id = Some(tx.id);
        self.quick_entry_form.locked_mode = true;
        self.quick_entry_form.mode = mode;
        self.quick_entry_form.source_wallet_id = Some(tx.source_wallet_id);
        self.quick_entry_form.category = tx.category;
        self.quick_entry_form.amount_input = amt_str.clone();
        self.quick_entry_form.description = desc_str.clone();
        self.quick_entry_form.paid_to = paid_str.clone();
        self.quick_entry_form.authorized_by = Some(tx.authorized_by);

        self.quick_entry_inputs.set_amount(&amt_str, window, cx);
        self.quick_entry_inputs
            .set_description(&desc_str, window, cx);
        self.quick_entry_inputs.set_paid_to(&paid_str, window, cx);
        self.sync_quick_entry_placeholder(window, cx);
        self.state.show_quick_entry = true;
        cx.notify();
    }

    pub fn close_quick_entry(&mut self, cx: &mut Context<Self>) {
        self.quick_entry_form.editing_tx_id = None;
        self.state.show_quick_entry = false;
        cx.notify();
    }

    pub fn set_quick_entry_mode(&mut self, mode: QuickEntryMode, cx: &mut Context<Self>) {
        self.quick_entry_form.mode = mode;
        self.sync_quick_entry_category_for_mode(mode);
        if mode == QuickEntryMode::Handover && self.quick_entry_form.destination_wallet_id.is_none()
        {
            self.quick_entry_form.destination_wallet_id = self
                .state
                .active_wallets()
                .iter()
                .find(|w| Some(w.id) != self.quick_entry_form.source_wallet_id)
                .map(|w| w.id);
        }
        cx.notify();
    }

    pub fn set_quick_entry_mode_with_window(
        &mut self,
        mode: QuickEntryMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_quick_entry_mode(mode, cx);
        self.sync_quick_entry_placeholder(window, cx);
    }

    fn sync_quick_entry_category_for_mode(&mut self, mode: QuickEntryMode) {
        let kind = match mode {
            QuickEntryMode::Income => CategoryKind::Income,
            QuickEntryMode::Expense | QuickEntryMode::Handover => CategoryKind::Expense,
        };
        let options = QuickEntryDialog::categories_for_kind(&self.state, kind);
        if !options
            .iter()
            .any(|c| c.eq_ignore_ascii_case(&self.quick_entry_form.category))
            && let Some(first) = options.into_iter().next()
        {
            self.quick_entry_form.category = first;
        }
    }

    fn sync_quick_entry_placeholder(&self, window: &mut Window, cx: &mut Context<Self>) {
        let key = match self.quick_entry_form.mode {
            QuickEntryMode::Income => "money_page.modal_income_desc_placeholder",
            QuickEntryMode::Expense | QuickEntryMode::Handover => {
                "money_page.modal_expense_desc_placeholder"
            }
        };
        let ph = umuryango_i18n::t(self.state.locale, key);
        self.quick_entry_inputs
            .set_description_placeholder(ph, window, cx);
    }

    pub fn set_quick_entry_amount_preset(
        &mut self,
        amount: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.quick_entry_form.amount_input = amount.clone();
        self.quick_entry_inputs.set_amount(&amount, window, cx);
        cx.notify();
    }

    pub fn submit_quick_entry(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let actor_id = self.state.user_id;
        let tx = match QuickEntryDialog::build_transaction(
            &self.quick_entry_form,
            &self.state.active_scope,
            actor_id,
            locale,
        ) {
            Ok(tx) => tx,
            Err(err) => {
                self.state.set_toast(err, true);
                cx.notify();
                return;
            }
        };

        if let Some(edit_id) = self.quick_entry_form.editing_tx_id {
            self.submit_updated_money_entry(edit_id, tx, cx);
            return;
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();

            let client = self.api.client.clone();
            let scope = self.state.active_scope;
            let actor_role = self.state.active_role;
            let req = CreateTransactionRequest {
                scope: scope.as_str().to_string(),
                family_id: scope.family_id(),
                source_wallet_id: tx.source_wallet_id,
                destination_wallet_id: if tx.tx_type == TransactionType::Handover {
                    tx.destination_wallet_id
                } else {
                    None
                },
                tx_type: tx.tx_type,
                amount: tx.amount,
                category: tx.category.clone(),
                description: tx.description.clone(),
                paid_to: tx.paid_to.clone(),
                receipt_url: None,
                tx_date: Some(tx.tx_date),
                idempotency_key: Some(tx.id),
            };

            let fut = self
                .api
                .run(async move { client.create_transaction(&req).await });

            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(result) => {
                            for w in &mut this.state.wallets {
                                if w.id == result.transaction.source_wallet_id {
                                    w.balance = result.source_wallet_balance;
                                }
                                if Some(w.id) == result.transaction.destination_wallet_id
                                    && let Some(dest_bal) = result.destination_wallet_balance
                                {
                                    w.balance = dest_bal;
                                }
                            }
                            this.state.transactions.insert(0, result.transaction);
                            this.state.show_quick_entry = false;
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "transactions.transaction_recorded"),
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
                                let db_lock = this.db.as_ref().and_then(|d| d.lock().ok());
                                match this.state.log_transaction_offline(
                                    tx,
                                    actor_role,
                                    db_lock.as_deref(),
                                ) {
                                    Ok(()) => {
                                        this.state.show_quick_entry = false;
                                        this.state.set_toast(
                                            umuryango_i18n::t(locale, "transactions.saved_offline"),
                                            false,
                                        );
                                    }
                                    Err(dom_err) => {
                                        this.state.set_toast(dom_err.to_string(), true);
                                    }
                                }
                            } else {
                                this.state.set_toast(err.user_message(locale), true);
                            }
                            cx.notify();
                        }
                    }
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = tx;
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    fn submit_updated_money_entry(
        &mut self,
        edit_id: Uuid,
        mut draft_tx: Transaction,
        cx: &mut Context<Self>,
    ) {
        let locale = self.state.locale;
        let Some(existing) = self
            .state
            .transactions
            .iter()
            .find(|t| t.id == edit_id)
            .cloned()
        else {
            return;
        };
        if !self.state.is_own_transaction(&existing) {
            self.state.set_toast(
                umuryango_i18n::t(locale, "money_page.only_own_entry_error"),
                true,
            );
            cx.notify();
            return;
        }
        draft_tx.id = existing.id;
        draft_tx.authorized_by = existing.authorized_by;
        draft_tx.tx_date = existing.tx_date;
        draft_tx.created_at = existing.created_at;

        if self.state.auth_token.is_none() {
            match self.apply_transaction_update_offline(&existing, draft_tx, true) {
                Ok(()) => {
                    self.quick_entry_form.editing_tx_id = None;
                    self.state.show_quick_entry = false;
                    self.state.set_toast(
                        umuryango_i18n::t(locale, "money_page.entry_updated_toast"),
                        false,
                    );
                }
                Err(msg) => self.state.set_toast(msg, true),
            }
            cx.notify();
            return;
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();
            let client = self.api.client.clone();
            let req = UpdateTransactionRequest {
                source_wallet_id: draft_tx.source_wallet_id,
                tx_type: draft_tx.tx_type,
                amount: draft_tx.amount,
                category: draft_tx.category.clone(),
                description: draft_tx.description.clone(),
            };
            let fut = self
                .api
                .run(async move { client.update_transaction(edit_id, &req).await });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(result) => {
                            for w in &mut this.state.wallets {
                                if w.id == result.transaction.source_wallet_id {
                                    w.balance = result.source_wallet_balance;
                                }
                            }
                            if let Some(slot) =
                                this.state.transactions.iter_mut().find(|t| t.id == edit_id)
                            {
                                *slot = result.transaction;
                            }
                            this.quick_entry_form.editing_tx_id = None;
                            this.state.show_quick_entry = false;
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "money_page.entry_updated_toast"),
                                false,
                            );
                            cx.notify();
                            this.refresh_active_scope(cx);
                        }
                        Err(err) if err.is_unauthorized() => this.handle_session_expired(cx),
                        Err(err) if err.is_network_error() => {
                            match this.apply_transaction_update_offline(&existing, draft_tx, true) {
                                Ok(()) => {
                                    this.quick_entry_form.editing_tx_id = None;
                                    this.state.show_quick_entry = false;
                                    this.state.set_toast(
                                        umuryango_i18n::t(locale, "money_page.entry_updated_toast"),
                                        false,
                                    );
                                }
                                Err(msg) => this.state.set_toast(msg, true),
                            }
                            cx.notify();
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
            let _ = draft_tx;
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    pub fn delete_money_entry(&mut self, tx_id: Uuid, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let Some(existing) = self
            .state
            .transactions
            .iter()
            .find(|t| t.id == tx_id)
            .cloned()
        else {
            return;
        };
        if !self.state.is_own_transaction(&existing) {
            self.state.set_toast(
                umuryango_i18n::t(locale, "money_page.only_own_entry_error"),
                true,
            );
            cx.notify();
            return;
        }
        if self.state.auth_token.is_none() {
            match self.apply_transaction_delete_offline(&existing, true) {
                Ok(()) => self.state.set_toast(
                    umuryango_i18n::t(locale, "money_page.entry_removed_toast"),
                    false,
                ),
                Err(msg) => self.state.set_toast(msg, true),
            }
            cx.notify();
            return;
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();
            let client = self.api.client.clone();
            let fut = self
                .api
                .run(async move { client.delete_transaction(tx_id).await });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(del_res) => {
                            if let Some(w) = this
                                .state
                                .wallets
                                .iter_mut()
                                .find(|w| w.id == del_res.wallet_id)
                            {
                                w.balance = del_res.wallet_balance;
                            }
                            this.state.transactions.retain(|t| t.id != tx_id);
                            if let Some(db_lock) = this.db.as_ref().and_then(|d| d.lock().ok()) {
                                let repo = CacheRepository::new(&db_lock);
                                let _ = repo.delete_transaction(tx_id);
                                let _ = repo.update_wallet_balance(
                                    del_res.wallet_id,
                                    del_res.wallet_balance,
                                );
                            }
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "money_page.entry_removed_toast"),
                                false,
                            );
                            cx.notify();
                            this.refresh_active_scope(cx);
                        }
                        Err(err) if err.is_unauthorized() => this.handle_session_expired(cx),
                        Err(err) if err.is_network_error() => {
                            match this.apply_transaction_delete_offline(&existing, true) {
                                Ok(()) => this.state.set_toast(
                                    umuryango_i18n::t(locale, "money_page.entry_removed_toast"),
                                    false,
                                ),
                                Err(msg) => this.state.set_toast(msg, true),
                            }
                            cx.notify();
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
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    fn apply_transaction_update_offline(
        &mut self,
        existing: &Transaction,
        updated: Transaction,
        enqueue_sync: bool,
    ) -> Result<(), String> {
        let mut staged_wallets = self.state.wallets.clone();
        if let Some(old_w) = staged_wallets
            .iter_mut()
            .find(|w| w.id == existing.source_wallet_id)
        {
            match existing.tx_type {
                TransactionType::Income => old_w.balance -= existing.amount,
                TransactionType::Expense => old_w.balance += existing.amount,
                TransactionType::Handover => {}
            }
            if updated.source_wallet_id != existing.source_wallet_id
                && old_w.balance < Decimal::ZERO
            {
                return Err(DomainError::InsufficientCustodyBalance {
                    wallet: old_w.name.clone(),
                    available: old_w.balance + existing.amount,
                    requested: existing.amount,
                }
                .to_string());
            }
        }
        LedgerValidator::validate_and_apply_transaction(
            &updated,
            self.state.active_role,
            &mut staged_wallets,
        )
        .map_err(|e| e.to_string())?;
        if let Some(neg) = staged_wallets.iter().find(|w| w.balance < Decimal::ZERO) {
            return Err(DomainError::InsufficientCustodyBalance {
                wallet: neg.name.clone(),
                available: Decimal::ZERO,
                requested: neg.balance.abs(),
            }
            .to_string());
        }
        self.state.wallets = staged_wallets;
        if let Some(slot) = self
            .state
            .transactions
            .iter_mut()
            .find(|t| t.id == existing.id)
        {
            *slot = updated.clone();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            let repo = CacheRepository::new(&db_lock);
            let _ = repo.save_transaction(&updated);
            for w in &self.state.wallets {
                let _ = repo.upsert_wallet(w);
            }
            if enqueue_sync {
                let queue = SyncQueueRepository::new(&db_lock);
                let _ = queue.enqueue(&SyncMutation::UpdateTransaction {
                    transaction_id: updated.id,
                    source_wallet_id: updated.source_wallet_id,
                    tx_type: updated.tx_type,
                    amount: updated.amount,
                    category: updated.category,
                    description: updated.description,
                });
                if let Ok(st) = queue.sync_status(false) {
                    self.state.sync_status = st;
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = enqueue_sync;
        Ok(())
    }

    fn apply_transaction_delete_offline(
        &mut self,
        existing: &Transaction,
        enqueue_sync: bool,
    ) -> Result<(), String> {
        if let Some(w) = self
            .state
            .wallets
            .iter_mut()
            .find(|w| w.id == existing.source_wallet_id)
        {
            match existing.tx_type {
                TransactionType::Income => {
                    if w.balance < existing.amount {
                        return Err(DomainError::InsufficientCustodyBalance {
                            wallet: w.name.clone(),
                            available: w.balance,
                            requested: existing.amount,
                        }
                        .to_string());
                    }
                    w.balance -= existing.amount;
                }
                TransactionType::Expense => w.balance += existing.amount,
                TransactionType::Handover => {}
            }
        }
        self.state.transactions.retain(|t| t.id != existing.id);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            let repo = CacheRepository::new(&db_lock);
            let _ = repo.delete_transaction(existing.id);
            for w in &self.state.wallets {
                let _ = repo.upsert_wallet(w);
            }
            if enqueue_sync {
                let queue = SyncQueueRepository::new(&db_lock);
                let _ = queue.enqueue(&SyncMutation::DeleteTransaction {
                    transaction_id: existing.id,
                });
                if let Ok(st) = queue.sync_status(false) {
                    self.state.sync_status = st;
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = enqueue_sync;
        Ok(())
    }

    pub fn open_modal(&mut self, modal: ActiveModal, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(modal, ActiveModal::AddProject) && !self.state.active_scope.is_family() {
            self.state.set_toast(
                umuryango_i18n::t(self.state.locale, "projects.family_scope_required"),
                true,
            );
            cx.notify();
            return;
        }
        self.state.entity_form = EntityFormState::default();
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

        #[cfg(not(target_arch = "wasm32"))]
        match modal {
            ActiveModal::AddWallet => {
                if primary.is_empty() {
                    self.state.set_toast(
                        umuryango_i18n::t(locale, "wallets.wallet_name_required"),
                        true,
                    );
                    cx.notify();
                    return;
                }
                let req = CreateWalletRequest {
                    name: primary,
                    channel: form.wallet_channel,
                    currency: "RWF".to_string(),
                    account_number: secondary,
                    custodian_id: Some(self.state.user_id),
                    scope: scope.as_str().to_string(),
                    family_id: scope.family_id(),
                };
                let client = self.api.client.clone();
                self.run_modal_mutation(
                    "wallets.wallet_created",
                    self.api
                        .run(async move { client.create_wallet(&req).await.map(|_| ()) }),
                    cx,
                );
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
                if primary.is_empty() {
                    self.state
                        .set_toast(umuryango_i18n::t(locale, "members.phone_required"), true);
                    cx.notify();
                    return;
                }
                let role = form.invite_role;
                let client = self.api.client.clone();
                self.run_modal_mutation(
                    "members.invite_sent",
                    self.api.run(async move {
                        client.invite_family_member(family_id, &primary, role).await
                    }),
                    cx,
                );
            }
        }

        #[cfg(target_arch = "wasm32")]
        {
            let _ = (modal, primary, secondary, scope);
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
