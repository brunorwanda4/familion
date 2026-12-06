//! Money page tab switching, filters, period menu, category sub-tab, and recurring schedule actions.

use chrono::Utc;
use gpui_kit::Context;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_api_client::CreateTransactionRequest;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::SyncStatus;
use umuryango_core_domain::models::{CategoryKind, Transaction};
use umuryango_i18n::t;
use uuid::Uuid;

use crate::RootView;
#[cfg(not(target_arch = "wasm32"))]
use crate::db_facade::RecurringRepository;
use crate::state::{
    CashFlowSubTab, CommitSubTab, MoneyCashflowFilter, MoneyLoanFilter, MoneyRecurringFilter,
    MoneyTab,
};

impl RootView {
    pub fn set_money_tab(&mut self, tab: MoneyTab, cx: &mut Context<Self>) {
        if self.state.money_tab != tab {
            self.state.money_tab = tab;
            self.state.money_filter_menu_open = false;
            cx.notify();
        }
    }

    pub fn set_cashflow_sub_tab(&mut self, tab: CashFlowSubTab, cx: &mut Context<Self>) {
        if self.state.cashflow_sub_tab != tab {
            self.state.cashflow_sub_tab = tab;
            self.state.money_filter_menu_open = false;
            cx.notify();
        }
    }

    pub fn open_money_cashflow_all_tab(&mut self, cx: &mut Context<Self>) {
        self.state.money_tab = MoneyTab::CashFlow;
        self.state.cashflow_sub_tab = CashFlowSubTab::All;
        self.state.money_filter_menu_open = false;
        cx.notify();
    }

    pub fn open_money_categories_tab(&mut self, cx: &mut Context<Self>) {
        self.state.money_tab = MoneyTab::CashFlow;
        self.state.cashflow_sub_tab = CashFlowSubTab::Categories;
        self.state.money_filter_menu_open = false;
        cx.notify();
    }

    pub fn set_commit_sub_tab(&mut self, tab: CommitSubTab, cx: &mut Context<Self>) {
        if self.state.commit_sub_tab != tab {
            self.state.commit_sub_tab = tab;
            self.state.money_filter_menu_open = false;
            cx.notify();
        }
    }

    pub fn set_money_share_kind(&mut self, kind: CategoryKind, cx: &mut Context<Self>) {
        if self.state.money_share_kind != kind {
            self.state.money_share_kind = kind;
            cx.notify();
        }
    }

    pub fn set_money_cashflow_filter(
        &mut self,
        filter: MoneyCashflowFilter,
        cx: &mut Context<Self>,
    ) {
        self.state.money_cashflow_filter = filter;
        self.state.money_filter_menu_open = false;
        cx.notify();
    }

    pub fn set_money_loan_filter(&mut self, filter: MoneyLoanFilter, cx: &mut Context<Self>) {
        self.state.money_loan_filter = filter;
        self.state.money_filter_menu_open = false;
        cx.notify();
    }

    pub fn set_money_recurring_filter(
        &mut self,
        filter: MoneyRecurringFilter,
        cx: &mut Context<Self>,
    ) {
        self.state.money_recurring_filter = filter;
        self.state.money_filter_menu_open = false;
        cx.notify();
    }

    pub fn set_period_menu_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.state.period_menu_open != open {
            self.state.period_menu_open = open;
            cx.notify();
        }
    }

    pub fn set_money_filter_menu_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.state.money_filter_menu_open != open {
            self.state.money_filter_menu_open = open;
            cx.notify();
        }
    }

    pub fn toggle_recurring_rule_active(&mut self, rule_id: Uuid, cx: &mut Context<Self>) {
        let Some(rule) = self
            .state
            .recurring_rules
            .iter_mut()
            .find(|r| r.id == rule_id)
        else {
            return;
        };
        rule.is_active = !rule.is_active;
        let next_active = rule.is_active;

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            let repo = RecurringRepository::new(&db_lock);
            let _ = repo.set_recurring_active(rule_id, next_active);
        }

        let key = if next_active {
            "money_page.recurring_resumed_toast"
        } else {
            "money_page.recurring_paused_toast"
        };
        self.state.set_toast(t(self.state.locale, key), false);
        cx.notify();
    }

    pub fn delete_recurring_rule(&mut self, rule_id: Uuid, cx: &mut Context<Self>) {
        let before = self.state.recurring_rules.len();
        self.state.recurring_rules.retain(|r| r.id != rule_id);
        if self.state.recurring_rules.len() == before {
            return;
        }

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            let repo = RecurringRepository::new(&db_lock);
            let _ = repo.delete_recurring_rule(rule_id);
        }

        self.state.set_toast(
            t(self.state.locale, "money_page.recurring_deleted_toast"),
            false,
        );
        cx.notify();
    }

    pub fn run_recurring_rule_now(&mut self, rule_id: Uuid, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let Some(rule) = self
            .state
            .recurring_rules
            .iter()
            .find(|r| r.id == rule_id)
            .cloned()
        else {
            return;
        };

        let wallet_id = self
            .state
            .wallets
            .iter()
            .find(|w| Some(w.id) == rule.wallet_id)
            .or_else(|| self.state.wallets.iter().find(|w| w.is_active))
            .or_else(|| self.state.wallets.first())
            .map(|w| w.id);

        let Some(source_wallet_id) = wallet_id else {
            self.state.set_toast(t(locale, "wallets.no_wallets"), true);
            cx.notify();
            return;
        };

        let now = Utc::now();
        let tx = Transaction {
            id: Uuid::new_v4(),
            scope: rule.scope,
            source_wallet_id,
            destination_wallet_id: None,
            tx_type: rule.tx_type,
            amount: rule.amount,
            currency: "RWF".to_string(),
            category: rule.category.clone(),
            description: Some(rule.title.clone()),
            authorized_by: self.state.user_id,
            paid_to: None,
            tx_date: now,
            created_at: now,
        };

        #[cfg(not(target_arch = "wasm32"))]
        if self.state.auth_token.is_some() && self.state.sync_status != SyncStatus::Offline {
            self.state.is_busy = true;
            cx.notify();

            let client = self.api.client.clone();
            let scope = self.state.active_scope;
            let actor_role = self.state.active_role;
            let req = CreateTransactionRequest {
                scope: scope.as_str().to_string(),
                family_id: scope.family_id(),
                source_wallet_id: tx.source_wallet_id,
                destination_wallet_id: None,
                tx_type: tx.tx_type,
                amount: tx.amount,
                category: tx.category.clone(),
                description: tx.description.clone(),
                paid_to: tx.paid_to.clone(),
                receipt_url: None,
                tx_date: Some(tx.tx_date),
                idempotency_key: Some(tx.id),
                authorized_by: None,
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
                            }
                            this.state.transactions.insert(0, result.transaction);
                            this.advance_recurring_rule_due_date(rule_id);
                            this.state
                                .set_toast(t(locale, "money_page.recurring_executed_toast"), false);
                            cx.notify();
                            this.refresh_active_scope(cx);
                        }
                        Err(err) if err.is_unauthorized() => this.handle_session_expired(cx),
                        Err(err) if err.is_network_error() => {
                            this.state.sync_status = SyncStatus::Offline;
                            let db_lock = this.db.as_ref().and_then(|d| d.lock().ok());
                            match this.state.log_transaction_offline(
                                tx,
                                actor_role,
                                db_lock.as_deref(),
                            ) {
                                Ok(()) => {
                                    drop(db_lock);
                                    this.advance_recurring_rule_due_date(rule_id);
                                    this.state
                                        .set_toast(t(locale, "transactions.saved_offline"), false);
                                }
                                Err(dom_err) => this.state.set_toast(dom_err.to_string(), true),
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
            return;
        }

        let actor_role = self.state.active_role;
        #[cfg(not(target_arch = "wasm32"))]
        let res = {
            let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
            self.state
                .log_transaction_offline(tx, actor_role, db_lock.as_deref())
        };
        #[cfg(target_arch = "wasm32")]
        let res = self.state.log_transaction_offline(tx, actor_role, None);

        match res {
            Ok(()) => {
                self.advance_recurring_rule_due_date(rule_id);
                self.state
                    .set_toast(t(locale, "money_page.recurring_executed_toast"), false);
            }
            Err(err) => self.state.set_toast(err.to_string(), true),
        }
        cx.notify();
    }

    fn advance_recurring_rule_due_date(&mut self, rule_id: Uuid) {
        let Some(rule) = self
            .state
            .recurring_rules
            .iter_mut()
            .find(|r| r.id == rule_id)
        else {
            return;
        };
        rule.next_due_date = rule.frequency.advance_date(rule.next_due_date);
        rule.updated_at = Utc::now();
        let updated = rule.clone();

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            let repo = RecurringRepository::new(&db_lock);
            let _ = repo.save_recurring_rule(&updated);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = updated;
    }
}
