//! Overview tab for the Money page (`Screen::Transactions`).
//!
//! Composes the shared Dashboard cards cleanly across mobile (vertical stack)
//! and tablet/desktop (2-column bento grid), adapting automatically for
//! Family vs. Personal scopes.

use gpui_kit::{Context, IntoElement, ParentElement, Styled, div, px};
use umuryango_i18n::t;

use crate::RootView;
use crate::components::dashboard::{
    CategorySpendingCard, GoalsFooterAction, GoalsHeaderAction, GoalsProgressCard,
    RecentTransactionsCard, RecentTxFooterAction, RecentTxMode, WalletStrip, WalletStripVariant,
    WeeklyCashflowCard,
};
use crate::screens::dashboard::formatters::DashboardLayoutTier;
use crate::screens::transactions::metrics::MoneyPageSnapshot;
use crate::state::AppState;
use crate::theme::SemanticTheme;

pub fn render_overview_tab(
    snap: &MoneyPageSnapshot,
    state: &AppState,
    tier: DashboardLayoutTier,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let locale = state.locale;
    let is_mobile = tier.is_mobile();
    let gap = px(tier.grid_gap_px());

    let cashflow_sub =
        t(locale, "dashboard.weekly_cash_flow_sub").replace("{month}", &snap.cashflow_month_name);

    let cashflow_card = WeeklyCashflowCard::render(
        &t(locale, "dashboard.income_vs_expense_title"),
        &cashflow_sub,
        &t(locale, "dashboard.legend_in"),
        &t(locale, "dashboard.legend_out"),
        &snap.cashflow_y_ticks,
        &snap.cashflow_bars,
        is_mobile,
        theme,
    );

    let breakdown_card = CategorySpendingCard::render_custom(
        "money-overview-flow-pie",
        &t(locale, "dashboard.spending_by_category_title"),
        &t(locale, "money_page.total_caps"),
        &snap.flow_total_compact,
        &t(locale, "dashboard.rwf_pct_header"),
        &t(locale, "money_page.no_period_activity"),
        &snap.flow_breakdown,
        is_mobile,
        theme,
    );

    let tx_mode = if snap.is_family {
        RecentTxMode::DetailedWithAvatar
    } else {
        RecentTxMode::CompactWithFilter(state.dashboard_tx_filter)
    };
    let recent_txs_card = RecentTransactionsCard::render_with_footer(
        "money-overview-recent-txs",
        &snap.overview_recent_txs,
        tx_mode,
        RecentTxFooterAction::SwitchToCashFlow,
        locale,
        is_mobile,
        theme,
        cx,
    );

    let wallet_variant = if snap.is_family {
        WalletStripVariant::FamilyCustody
    } else {
        WalletStripVariant::PersonalWallets
    };
    let wallet_strip = WalletStrip::render(
        "money-overview-wallets",
        &snap.wallets,
        wallet_variant,
        tier,
        state.can_create_wallet(),
        locale,
        theme,
        cx,
    );

    let goals_empty = (!snap.is_family).then(|| t(locale, "money_page.personal_goals_empty"));
    let goals_card = GoalsProgressCard::render_with_actions(
        "money-overview-goals",
        &snap.overview_goals,
        GoalsHeaderAction::None,
        GoalsFooterAction::SwitchToSavingsTab,
        goals_empty,
        locale,
        is_mobile,
        theme,
        cx,
    );

    if is_mobile {
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(gap)
            .child(cashflow_card)
            .child(breakdown_card)
            .child(recent_txs_card)
            .child(wallet_strip)
            .child(goals_card)
    } else {
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(gap)
            .child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(2)
                    .gap(gap)
                    .child(cashflow_card)
                    .child(breakdown_card),
            )
            .child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(2)
                    .gap(gap)
                    .child(recent_txs_card)
                    .child(goals_card),
            )
            .child(wallet_strip)
    }
}
