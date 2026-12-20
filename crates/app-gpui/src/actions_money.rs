//! Money page tab switching, filters, and period menu actions.

use gpui_kit::Context;

use crate::RootView;
use crate::state::{
    CashFlowSubTab, CommitSubTab, MoneyCashflowFilter, MoneyLoanFilter, MoneyRecurringFilter,
    MoneyTab,
};

impl RootView {
    pub fn set_money_tab(&mut self, tab: MoneyTab, cx: &mut Context<Self>) {
        if self.state.money_tab != tab {
            self.state.money_tab = tab;
            self.state.money_filter_menu_open = false;
            self.state.selected_recurring_rule_id = None;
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

    pub fn open_money_cashflow_ledger_tab(&mut self, cx: &mut Context<Self>) {
        self.state.money_tab = MoneyTab::CashFlow;
        self.state.cashflow_sub_tab = CashFlowSubTab::CashFlow;
        self.state.money_filter_menu_open = false;
        self.state.selected_recurring_rule_id = None;
        cx.notify();
    }

    pub fn open_money_categories_tab(&mut self, cx: &mut Context<Self>) {
        self.state.money_tab = MoneyTab::CashFlow;
        self.state.cashflow_sub_tab = CashFlowSubTab::Categories;
        self.state.money_filter_menu_open = false;
        self.state.selected_recurring_rule_id = None;
        cx.notify();
    }

    pub fn set_commit_sub_tab(&mut self, tab: CommitSubTab, cx: &mut Context<Self>) {
        if self.state.commit_sub_tab != tab {
            self.state.commit_sub_tab = tab;
            self.state.money_filter_menu_open = false;
            self.state.selected_recurring_rule_id = None;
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
}
