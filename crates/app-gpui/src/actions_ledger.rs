//! Ledger mutation actions for `RootView`: Quick Entry transactions
//! and offline transaction update/delete mutations.

use gpui_kit::{Context, Window};
use rust_decimal::Decimal;
use umuryango_core_domain::DomainError;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::SyncStatus;
use umuryango_core_domain::ledger::LedgerValidator;
use umuryango_core_domain::models::{CategoryKind, Transaction, TransactionType};
use uuid::Uuid;

use crate::RootView;
use crate::common::format_money_with_commas;
use crate::components::quick_entry::{QuickEntryDialog, QuickEntryMode};
#[cfg(not(target_arch = "wasm32"))]
use crate::db_facade::{CacheRepository, SyncMutation, SyncQueueRepository};
use crate::screens::dashboard::metrics::DashboardPeriod;
use crate::state::DashboardTxFilter;

#[cfg(not(target_arch = "wasm32"))]
use umuryango_api_client::{CreateTransactionRequest, UpdateTransactionRequest};

impl RootView {
    pub fn set_dashboard_period(&mut self, period: DashboardPeriod, cx: &mut Context<Self>) {
        if self.state.dashboard_period != Some(period) {
            self.state.dashboard_period = Some(period);
            cx.notify();
        }
    }

    pub fn set_dashboard_tx_filter(&mut self, filter: DashboardTxFilter, cx: &mut Context<Self>) {
        if self.state.dashboard_tx_filter != filter {
            self.state.dashboard_tx_filter = filter;
            cx.notify();
        }
    }

    pub fn open_quick_handover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_quick_entry(window, cx);
        if self.state.active_scope.is_family() {
            self.quick_entry_form.locked_mode = true;
            self.set_quick_entry_mode(QuickEntryMode::Handover, cx);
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
        self.set_quick_entry_mode(mode, cx);
    }

    pub fn open_quick_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quick_entry_form.editing_tx_id = None;
        self.quick_entry_form.sms_fingerprint = None;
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
        self.quick_entry_form.authorized_by = if !self.state.user_id.is_nil() {
            Some(self.state.user_id)
        } else {
            self.state.family_members.first().map(|m| m.user_id)
        };

        self.sync_quick_entry_category_for_mode(self.quick_entry_form.mode);
        self.quick_entry_form.amount_input.clear();
        self.quick_entry_form.description.clear();
        self.quick_entry_form.paid_to.clear();
        self.quick_entry_inputs.reset(window, cx);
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
        let amt_str = format_money_with_commas(&tx.amount.normalize().to_string());
        let desc_str = tx.description.clone().unwrap_or_default();
        let paid_str = tx.paid_to.clone().unwrap_or_default();

        self.quick_entry_form.editing_tx_id = Some(tx.id);
        self.quick_entry_form.sms_fingerprint = None;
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
        self.state.show_quick_entry = true;
        cx.notify();
    }

    pub fn close_quick_entry(&mut self, cx: &mut Context<Self>) {
        self.quick_entry_form.editing_tx_id = None;
        self.quick_entry_form.sms_fingerprint = None;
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

    pub fn set_quick_entry_amount_preset(
        &mut self,
        amount: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let formatted = format_money_with_commas(&amount);
        self.quick_entry_form.amount_input = formatted.clone();
        self.quick_entry_inputs.set_amount(&formatted, window, cx);
        cx.notify();
    }

    pub fn submit_quick_entry(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let actor_id = self.state.user_id;
        let is_family_admin = self.state.is_family_admin();
        let tx = match QuickEntryDialog::build_transaction(
            &self.quick_entry_form,
            &self.state.active_scope,
            actor_id,
            is_family_admin,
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
        if self.state.auth_token.is_none() || self.state.sync_status == SyncStatus::Offline {
            let actor_role = self.state.active_role;
            let tx_id = tx.id;
            let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
            match self
                .state
                .log_transaction_offline(tx, actor_role, db_lock.as_deref())
            {
                Ok(()) => {
                    drop(db_lock);
                    self.complete_sms_capture_after_save(tx_id, cx);
                    self.state.show_quick_entry = false;
                    self.state.set_toast(
                        umuryango_i18n::t(locale, "transactions.saved_offline"),
                        false,
                    );
                }
                Err(dom_err) => {
                    self.state.set_toast(dom_err.to_string(), true);
                }
            }
            cx.notify();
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
                authorized_by: if scope.is_family() && is_family_admin {
                    Some(tx.authorized_by)
                } else {
                    None
                },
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
                            let tx_id = result.transaction.id;
                            this.state.transactions.insert(0, result.transaction);
                            this.complete_sms_capture_after_save(tx_id, cx);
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
                                this.state.sync_status = SyncStatus::Offline;
                                let tx_id = tx.id;
                                let db_lock = this.db.as_ref().and_then(|d| d.lock().ok());
                                match this.state.log_transaction_offline(
                                    tx,
                                    actor_role,
                                    db_lock.as_deref(),
                                ) {
                                    Ok(()) => {
                                        drop(db_lock);
                                        this.complete_sms_capture_after_save(tx_id, cx);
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

        #[cfg(not(target_arch = "wasm32"))]
        let is_offline_now =
            self.state.auth_token.is_none() || self.state.sync_status == SyncStatus::Offline;
        #[cfg(target_arch = "wasm32")]
        let is_offline_now = self.state.auth_token.is_none();

        if is_offline_now {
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
                            this.state.sync_status = SyncStatus::Offline;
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
        #[cfg(not(target_arch = "wasm32"))]
        let is_offline_now =
            self.state.auth_token.is_none() || self.state.sync_status == SyncStatus::Offline;
        #[cfg(target_arch = "wasm32")]
        let is_offline_now = self.state.auth_token.is_none();

        if is_offline_now {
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
                            this.state.sync_status = SyncStatus::Offline;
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
}
