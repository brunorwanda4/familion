//! Offline queueing and local SQLite persistence helpers for entity modals.

use chrono::Utc;
use gpui_kit::Context;
use rust_decimal::Decimal;
use umuryango_core_domain::models::{FuturePlan, Loan, LoanStatus, Wallet};
use uuid::Uuid;

use crate::RootView;
use crate::db_facade::{CacheRepository, SyncMutation, SyncQueueRepository};

impl RootView {
    pub(crate) fn insert_and_persist_wallet(&mut self, wallet: &Wallet) {
        if let Some(slot) = self.state.wallets.iter_mut().find(|w| w.id == wallet.id) {
            *slot = wallet.clone();
        } else {
            self.state.wallets.push(wallet.clone());
        }
        self.state.wallets.sort_by_key(|w| w.name.to_lowercase());
        if let Some(cid) = wallet.custodian_id
            && let Some(name) = self.state.actor_name(cid)
        {
            self.state.wallet_custodian_names.insert(wallet.id, name);
        }
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            let repo = CacheRepository::new(&db_lock);
            let _ = repo.upsert_wallet(wallet);
        }
        if self.state.show_quick_entry {
            self.quick_entry_form.source_wallet_id = Some(wallet.id);
        }
    }

    pub(crate) fn apply_create_wallet_offline(&mut self, wallet: Wallet, cx: &mut Context<Self>) {
        let locale = self.state.locale;
        self.insert_and_persist_wallet(&wallet);
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            let queue = SyncQueueRepository::new(&db_lock);
            let _ = queue.enqueue(&SyncMutation::CreateWallet {
                local_wallet_id: wallet.id,
                scope: wallet.scope.as_str().to_string(),
                family_id: wallet.scope.family_id(),
                name: wallet.name,
                channel: wallet.channel,
                currency: wallet.currency,
                account_number: wallet.account_number,
                custodian_id: wallet.custodian_id,
            });
            if let Ok(st) = queue.sync_status(false) {
                self.state.sync_status = st;
            }
        }
        self.state.active_modal = None;
        self.state
            .set_toast(umuryango_i18n::t(locale, "wallets.wallet_created"), false);
        cx.notify();
    }

    pub(crate) fn apply_create_loan_offline(&mut self, loan: Loan, cx: &mut Context<Self>) {
        let locale = self.state.locale;
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            let _ = CacheRepository::new(&db_lock).save_loan(&loan);
            let queue = SyncQueueRepository::new(&db_lock);
            let _ = queue.enqueue(&SyncMutation::CreateLoan {
                local_loan_id: loan.id,
                scope: loan.scope.as_str().to_string(),
                family_id: loan.scope.family_id(),
                counterparty_name: loan.counterparty_name.clone(),
                principal_amount: loan.principal_amount,
                interest_rate: Some(loan.interest_rate),
                due_date: loan.due_date,
                direction: loan.direction,
                notes: loan.notes.clone(),
            });
            if let Ok(st) = queue.sync_status(false) {
                self.state.sync_status = st;
            }
        }
        self.state.loans.insert(0, loan);
        self.sync_android_local_reminders();
        self.state.active_modal = None;
        self.state
            .set_toast(umuryango_i18n::t(locale, "loans.loan_created"), false);
        cx.notify();
    }

    pub(crate) fn apply_repay_loan_offline(
        &mut self,
        loan_id: Uuid,
        amount: Decimal,
        cx: &mut Context<Self>,
    ) {
        let locale = self.state.locale;
        let updated_loan = if let Some(loan) = self.state.loans.iter_mut().find(|l| l.id == loan_id)
        {
            let new_balance = (loan.balance_remaining - amount).max(Decimal::ZERO);
            loan.balance_remaining = new_balance;
            loan.status = if new_balance == Decimal::ZERO {
                LoanStatus::Repaid
            } else {
                LoanStatus::Active
            };
            loan.updated_at = Utc::now();
            Some(loan.clone())
        } else {
            None
        };
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            if let Some(ref loan) = updated_loan {
                let _ = CacheRepository::new(&db_lock).save_loan(loan);
            }
            let queue = SyncQueueRepository::new(&db_lock);
            let _ = queue.enqueue(&SyncMutation::RepayLoan {
                idempotency_key: Uuid::new_v4(),
                loan_id,
                amount,
            });
            if let Ok(st) = queue.sync_status(false) {
                self.state.sync_status = st;
            }
        }
        self.sync_android_local_reminders();
        self.state.active_modal = None;
        self.state
            .set_toast(umuryango_i18n::t(locale, "loans.repayment_recorded"), false);
        cx.notify();
    }

    pub(crate) fn apply_create_plan_offline(&mut self, plan: FuturePlan, cx: &mut Context<Self>) {
        let locale = self.state.locale;
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            let _ = CacheRepository::new(&db_lock).save_future_plan(&plan);
            let queue = SyncQueueRepository::new(&db_lock);
            let _ = queue.enqueue(&SyncMutation::CreatePlan {
                local_plan_id: plan.id,
                scope: plan.scope.as_str().to_string(),
                family_id: plan.scope.family_id(),
                title: plan.title.clone(),
                description: plan.description.clone(),
                estimated_cost: plan.estimated_cost,
                target_date: plan.target_date,
            });
            if let Ok(st) = queue.sync_status(false) {
                self.state.sync_status = st;
            }
        }
        self.state.future_plans.insert(0, plan);
        self.state.active_modal = None;
        self.state.set_toast(
            umuryango_i18n::t(locale, "future_plans.plan_created"),
            false,
        );
        cx.notify();
    }

    pub(crate) fn apply_allocate_plan_offline(
        &mut self,
        plan_id: Uuid,
        amount: Decimal,
        cx: &mut Context<Self>,
    ) {
        let locale = self.state.locale;
        let updated_plan =
            if let Some(plan) = self.state.future_plans.iter_mut().find(|p| p.id == plan_id) {
                plan.is_achieved = amount >= plan.estimated_cost;
                plan.updated_at = Utc::now();
                Some(plan.clone())
            } else {
                None
            };
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            if let Some(ref plan) = updated_plan {
                let _ = CacheRepository::new(&db_lock).save_future_plan(plan);
            }
            let queue = SyncQueueRepository::new(&db_lock);
            let _ = queue.enqueue(&SyncMutation::AllocatePlan {
                idempotency_key: Uuid::new_v4(),
                plan_id,
                amount,
            });
            if let Ok(st) = queue.sync_status(false) {
                self.state.sync_status = st;
            }
        }
        self.state.active_modal = None;
        self.state.set_toast(
            umuryango_i18n::t(locale, "future_plans.funds_allocated"),
            false,
        );
        cx.notify();
    }
}
