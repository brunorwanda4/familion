//! Recurring rule detail navigation, create/edit modals, payment recording (Early/On-Time/Late),
//! pause/resume, and deletion actions for `RootView`.

use std::str::FromStr;

use chrono::{Datelike, Utc};
use gpui_kit::{Context, Window};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_api_client::CreateTransactionRequest;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::SyncStatus;
use umuryango_core_domain::models::{
    RecurringPaymentRecord, RecurringPaymentTiming, RecurringRule, Transaction, TransactionType,
};
use umuryango_i18n::{Locale, t, t_args};
use uuid::Uuid;

use crate::RootView;
use crate::components::quick_entry::QuickEntryDialog;
use crate::components::recurring_form::{
    category_kind_for_tx, compute_recurring_next_due_date, resolve_selected_category,
};
#[cfg(not(target_arch = "wasm32"))]
use crate::db_facade::RecurringRepository;
use crate::screens::dashboard::formatters::format_grouped_i128;
use crate::state::{ActiveModal, CommitSubTab, MoneyTab, Screen};

impl RootView {
    pub fn open_recurring_detail(&mut self, rule_id: Uuid, cx: &mut Context<Self>) {
        let return_screen = self.state.current_screen;
        if return_screen != Screen::Transactions {
            self.state.money_tab = MoneyTab::Commit;
            self.state.commit_sub_tab = CommitSubTab::Recurring;
            self.select_screen(Screen::Transactions, cx);
        } else {
            self.state.money_tab = MoneyTab::Commit;
            self.state.commit_sub_tab = CommitSubTab::Recurring;
        }
        self.state.selected_recurring_rule_id = Some(rule_id);
        self.state.recurring_detail_return_screen = Some(return_screen);
        cx.notify();
    }

    pub fn close_recurring_detail(&mut self, cx: &mut Context<Self>) {
        let return_screen = self
            .state
            .recurring_detail_return_screen
            .take()
            .filter(|s| s.requires_auth())
            .unwrap_or(Screen::Transactions);
        self.state.selected_recurring_rule_id = None;
        if return_screen == Screen::Transactions {
            self.state.money_tab = MoneyTab::Commit;
            self.state.commit_sub_tab = CommitSubTab::Recurring;
            cx.notify();
        } else {
            self.select_screen(return_screen, cx);
        }
    }

    pub fn open_edit_recurring_modal(
        &mut self,
        rule_id: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(rule) = self
            .state
            .recurring_rules
            .iter()
            .find(|r| r.id == rule_id)
            .cloned()
        else {
            return;
        };

        let grouped_amount = format_grouped_i128(rule.amount.round().to_i128().unwrap_or(0));
        let recipient_name = rule.recipient_name.clone().unwrap_or_default();
        let recipient_wallet_name = rule.recipient_wallet_name.clone().unwrap_or_default();

        self.entity_modal_inputs.reset(window, cx);
        self.state.entity_form = Default::default();
        self.state.entity_form.primary_text = rule.title.clone();
        self.state.entity_form.amount_text = grouped_amount.clone();
        self.state.entity_form.recurring_tx_type = rule.tx_type;
        self.state.entity_form.recurring_frequency = rule.frequency;
        self.state.entity_form.recurring_wallet_id = rule.wallet_id;
        self.state.entity_form.recurring_category = rule.category.clone();
        self.state.entity_form.recurring_weekday =
            rule.next_due_date.weekday().num_days_from_monday();
        self.state.entity_form.recurring_month_day = rule.next_due_date.day();
        self.state.entity_form.recurring_yearly_month = rule.next_due_date.month();
        self.state.entity_form.recurring_yearly_day = rule.next_due_date.day();
        self.state.entity_form.recurring_next_due_override = Some(rule.next_due_date);
        self.state.entity_form.recurring_date_picker_open = false;
        self.state.entity_form.recurring_recipient_member_id = rule.recipient_member_id;
        self.state.entity_form.recurring_recipient_name = recipient_name.clone();
        self.state.entity_form.recurring_recipient_wallet_id = rule.recipient_wallet_id;
        self.state.entity_form.recurring_recipient_wallet_name = recipient_wallet_name.clone();

        self.entity_modal_inputs
            .primary
            .update(cx, |input, cx| input.set_value(&rule.title, window, cx));
        self.entity_modal_inputs
            .amount
            .update(cx, |input, cx| input.set_value(&grouped_amount, window, cx));
        self.entity_modal_inputs
            .recurring_recipient_name
            .update(cx, |input, cx| input.set_value(&recipient_name, window, cx));
        self.entity_modal_inputs
            .recurring_recipient_wallet
            .update(cx, |input, cx| {
                input.set_value(&recipient_wallet_name, window, cx)
            });

        self.state.active_modal = Some(ActiveModal::EditRecurring { rule_id });
        cx.notify();
    }

    pub fn open_pay_recurring_modal(
        &mut self,
        rule_id: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(rule) = self
            .state
            .recurring_rules
            .iter()
            .find(|r| r.id == rule_id)
            .cloned()
        else {
            return;
        };

        let grouped_amount = format_grouped_i128(rule.amount.round().to_i128().unwrap_or(0));
        let default_wallet = rule
            .wallet_id
            .filter(|id| self.state.wallets.iter().any(|w| w.id == *id))
            .or_else(|| {
                self.state
                    .wallets
                    .iter()
                    .find(|w| w.is_active)
                    .map(|w| w.id)
            })
            .or_else(|| self.state.wallets.first().map(|w| w.id));
        let recipient_name = rule.recipient_name.clone().unwrap_or_default();
        let recipient_wallet_name = rule.recipient_wallet_name.clone().unwrap_or_default();

        self.entity_modal_inputs.reset(window, cx);
        self.state.entity_form = Default::default();
        self.state.entity_form.amount_text = grouped_amount.clone();
        self.state.entity_form.recurring_tx_type = rule.tx_type;
        self.state.entity_form.recurring_pay_date = Utc::now().date_naive();
        self.state.entity_form.recurring_pay_date_picker_open = false;
        self.state.entity_form.recurring_pay_wallet_id = default_wallet;
        self.state.entity_form.recurring_recipient_member_id = rule.recipient_member_id;
        self.state.entity_form.recurring_recipient_name = recipient_name.clone();
        self.state.entity_form.recurring_recipient_wallet_id = rule.recipient_wallet_id;
        self.state.entity_form.recurring_recipient_wallet_name = recipient_wallet_name.clone();

        self.entity_modal_inputs
            .amount
            .update(cx, |input, cx| input.set_value(&grouped_amount, window, cx));
        self.entity_modal_inputs
            .recurring_recipient_name
            .update(cx, |input, cx| input.set_value(&recipient_name, window, cx));
        self.entity_modal_inputs
            .recurring_recipient_wallet
            .update(cx, |input, cx| {
                input.set_value(&recipient_wallet_name, window, cx)
            });

        self.state.active_modal = Some(ActiveModal::PayRecurring { rule_id });
        cx.notify();
    }

    pub(crate) fn submit_save_recurring_modal(
        &mut self,
        edit_rule_id: Option<Uuid>,
        cx: &mut Context<Self>,
    ) {
        let locale = self.state.locale;
        let form = self.state.entity_form.clone();
        let primary = form.primary_text.trim().to_string();
        if primary.is_empty() {
            self.state
                .set_toast(t(locale, "money_page.recurring_title_required"), true);
            cx.notify();
            return;
        }
        let Ok(amount) = parse_positive_amount(&form.amount_text) else {
            self.state
                .set_toast(t(locale, "errors.invalid_amount"), true);
            cx.notify();
            return;
        };

        let wallet_id = form
            .recurring_wallet_id
            .filter(|id| self.state.wallets.iter().any(|w| w.id == *id))
            .or_else(|| self.state.active_wallets().first().map(|w| w.id))
            .or_else(|| self.state.wallets.first().map(|w| w.id));

        let cats = QuickEntryDialog::categories_for_kind(
            &self.state,
            category_kind_for_tx(form.recurring_tx_type),
        );
        let category = opt_non_empty(&form.recurring_category).unwrap_or_else(|| {
            let resolved = resolve_selected_category("", &cats);
            if !resolved.is_empty() {
                resolved
            } else if form.recurring_tx_type == TransactionType::Income {
                "Salary".to_string()
            } else {
                "General".to_string()
            }
        });

        let (recipient_member_id, recipient_name, recipient_wallet_id, recipient_wallet_name) =
            if form.recurring_tx_type == TransactionType::Expense {
                self.resolve_recurring_recipient(&form)
            } else {
                (None, None, None, None)
            };

        let now = Utc::now();
        let next_due_date = if edit_rule_id.is_some() {
            form.recurring_next_due_override.unwrap_or_else(|| {
                compute_recurring_next_due_date(
                    now.date_naive(),
                    form.recurring_frequency,
                    form.recurring_weekday,
                    form.recurring_month_day,
                    form.recurring_yearly_month,
                    form.recurring_yearly_day,
                )
            })
        } else {
            compute_recurring_next_due_date(
                now.date_naive(),
                form.recurring_frequency,
                form.recurring_weekday,
                form.recurring_month_day,
                form.recurring_yearly_month,
                form.recurring_yearly_day,
            )
        };

        let (rule, toast_key) = if let Some(rule_id) = edit_rule_id {
            let Some(existing) = self
                .state
                .recurring_rules
                .iter_mut()
                .find(|r| r.id == rule_id)
            else {
                return;
            };
            existing.tx_type = form.recurring_tx_type;
            existing.title = primary;
            existing.amount = amount;
            existing.frequency = form.recurring_frequency;
            existing.next_due_date = next_due_date;
            existing.wallet_id = wallet_id;
            existing.category = category;
            existing.recipient_member_id = recipient_member_id;
            existing.recipient_name = recipient_name;
            existing.recipient_wallet_id = recipient_wallet_id;
            existing.recipient_wallet_name = recipient_wallet_name;
            existing.updated_at = now;
            (existing.clone(), "money_page.recurring_updated_toast")
        } else {
            let created = RecurringRule {
                id: Uuid::new_v4(),
                scope: self.state.active_scope,
                tx_type: form.recurring_tx_type,
                title: primary,
                amount,
                frequency: form.recurring_frequency,
                next_due_date,
                wallet_id,
                category,
                recipient_member_id,
                recipient_name,
                recipient_wallet_id,
                recipient_wallet_name,
                is_active: true,
                created_at: now,
                updated_at: now,
            };
            self.state.recurring_rules.insert(0, created.clone());
            (created, "money_page.recurring_created_toast")
        };

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            let repo = RecurringRepository::new(&db_lock);
            let _ = repo.save_recurring_rule(&rule);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = rule;

        self.sync_android_local_reminders();
        self.state.active_modal = None;
        self.state.entity_form.recurring_date_picker_open = false;
        self.state.set_toast(t(locale, toast_key), false);
        cx.notify();
    }

    pub(crate) fn submit_pay_recurring_modal(&mut self, rule_id: Uuid, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let form = self.state.entity_form.clone();
        let Some(rule) = self
            .state
            .recurring_rules
            .iter()
            .find(|r| r.id == rule_id)
            .cloned()
        else {
            return;
        };

        let Ok(amount) = parse_positive_amount(&form.amount_text) else {
            self.state
                .set_toast(t(locale, "errors.invalid_amount"), true);
            cx.notify();
            return;
        };

        let source_wallet_id = form
            .recurring_pay_wallet_id
            .or(rule.wallet_id)
            .filter(|id| self.state.wallets.iter().any(|w| w.id == *id))
            .or_else(|| {
                self.state
                    .wallets
                    .iter()
                    .find(|w| w.is_active)
                    .map(|w| w.id)
            })
            .or_else(|| self.state.wallets.first().map(|w| w.id));

        let Some(source_wallet_id) = source_wallet_id else {
            self.state.set_toast(t(locale, "wallets.no_wallets"), true);
            cx.notify();
            return;
        };

        let paid_date = form.recurring_pay_date;
        let scheduled_due_date = rule.next_due_date;
        let timing = RecurringPaymentTiming::from_dates(scheduled_due_date, paid_date);
        let timing_label = format_timing_text(locale, timing);
        let note = opt_non_empty(&form.secondary_text);

        let (recipient_member_id, recipient_name, recipient_wallet_id, recipient_wallet_name) =
            if rule.tx_type == TransactionType::Expense {
                self.resolve_recurring_recipient(&form)
            } else {
                (None, None, None, None)
            };

        let paid_to = format_paid_to(recipient_name.as_deref(), recipient_wallet_name.as_deref());
        let now = Utc::now();
        let tx_date = paid_date.and_time(now.time()).and_utc();
        let tx = Transaction {
            id: Uuid::new_v4(),
            scope: rule.scope,
            source_wallet_id,
            destination_wallet_id: None,
            tx_type: rule.tx_type,
            amount,
            currency: "RWF".to_string(),
            category: rule.category.clone(),
            description: note.clone().or_else(|| Some(rule.title.clone())),
            authorized_by: self.state.user_id,
            paid_to: paid_to.clone(),
            tx_date,
            created_at: now,
        };

        let wallet_name = Some(self.state.wallet_name(source_wallet_id));
        let payment_record = RecurringPaymentRecord {
            id: Uuid::new_v4(),
            recurring_rule_id: rule.id,
            scope: rule.scope,
            transaction_id: Some(tx.id),
            tx_type: rule.tx_type,
            amount,
            scheduled_due_date,
            paid_date,
            wallet_id: Some(source_wallet_id),
            wallet_name,
            recipient_member_id,
            recipient_name,
            recipient_wallet_id,
            recipient_wallet_name,
            note,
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
                            this.record_recurring_payment_and_advance(rule_id, payment_record);
                            this.state.active_modal = None;
                            this.state.entity_form.recurring_pay_date_picker_open = false;
                            this.state.set_toast(
                                t_args(
                                    locale,
                                    "money_page.recurring_paid_timing_toast",
                                    &[("timing", &timing_label)],
                                ),
                                false,
                            );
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
                                    this.record_recurring_payment_and_advance(
                                        rule_id,
                                        payment_record,
                                    );
                                    this.state.active_modal = None;
                                    this.state.entity_form.recurring_pay_date_picker_open = false;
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
                self.record_recurring_payment_and_advance(rule_id, payment_record);
                self.state.active_modal = None;
                self.state.entity_form.recurring_pay_date_picker_open = false;
                self.state.set_toast(
                    t_args(
                        locale,
                        "money_page.recurring_paid_timing_toast",
                        &[("timing", &timing_label)],
                    ),
                    false,
                );
            }
            Err(err) => self.state.set_toast(err.to_string(), true),
        }
        cx.notify();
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

        self.sync_android_local_reminders();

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
        self.state
            .recurring_payments
            .retain(|p| p.recurring_rule_id != rule_id);
        if self.state.selected_recurring_rule_id == Some(rule_id) {
            self.state.selected_recurring_rule_id = None;
        }

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            let repo = RecurringRepository::new(&db_lock);
            let _ = repo.delete_recurring_rule(rule_id);
        }

        self.sync_android_local_reminders();

        self.state.set_toast(
            t(self.state.locale, "money_page.recurring_deleted_toast"),
            false,
        );
        cx.notify();
    }

    fn record_recurring_payment_and_advance(
        &mut self,
        rule_id: Uuid,
        record: RecurringPaymentRecord,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            let repo = RecurringRepository::new(&db_lock);
            let _ = repo.save_recurring_payment(&record);
        }
        self.state.recurring_payments.insert(0, record);

        if let Some(rule) = self
            .state
            .recurring_rules
            .iter_mut()
            .find(|r| r.id == rule_id)
        {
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

        self.sync_android_local_reminders();
    }

    fn resolve_recurring_recipient(
        &self,
        form: &crate::state::EntityFormState,
    ) -> (Option<Uuid>, Option<String>, Option<Uuid>, Option<String>) {
        let member_id = form.recurring_recipient_member_id;
        let person_name = opt_non_empty(&form.recurring_recipient_name)
            .or_else(|| member_id.and_then(|uid| self.state.actor_name(uid)));

        let wallet_id = form
            .recurring_recipient_wallet_id
            .filter(|id| self.state.wallets.iter().any(|w| w.id == *id));
        let wallet_name = opt_non_empty(&form.recurring_recipient_wallet_name)
            .or_else(|| wallet_id.map(|id| self.state.wallet_name(id)));

        (member_id, person_name, wallet_id, wallet_name)
    }
}

pub(crate) fn format_timing_text(locale: Locale, timing: RecurringPaymentTiming) -> String {
    match timing {
        RecurringPaymentTiming::Early { days } => t_args(
            locale,
            "money_page.recurring_timing_early",
            &[("days", &days.to_string())],
        ),
        RecurringPaymentTiming::OnTime => t(locale, "money_page.recurring_timing_on_time"),
        RecurringPaymentTiming::Late { days } => t_args(
            locale,
            "money_page.recurring_timing_late",
            &[("days", &days.to_string())],
        ),
    }
}

fn format_paid_to(person: Option<&str>, wallet: Option<&str>) -> Option<String> {
    match (
        person.map(str::trim).filter(|s| !s.is_empty()),
        wallet.map(str::trim).filter(|s| !s.is_empty()),
    ) {
        (Some(p), Some(w)) => Some(format!("{p} · {w}")),
        (Some(p), None) => Some(p.to_string()),
        (None, Some(w)) => Some(w.to_string()),
        (None, None) => None,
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
