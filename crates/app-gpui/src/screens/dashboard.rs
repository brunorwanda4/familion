//! Responsive Family & Personal Dashboard (`Screen::Dashboard`).
//!
//! Composes reusable cards from [`crate::components::dashboard`] across:
//! - Mobile (`Compact` / `NarrowMobile`, `< 680px`): single-column stacked order matching the
//!   Family and Personal mobile layouts cleanly.
//! - Tablet (`Medium`, `680px .. 1060px`) & Desktop (`Wide`, `>= 1060px`): responsive 2-column
//!   bento grid and multi-column wallet strip.

#[path = "dashboard/formatters.rs"]
pub mod formatters;
#[path = "dashboard/metrics.rs"]
pub mod metrics;

use gpui_kit::{
    Context, ElementId, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, Window, div, px,
};
use umuryango_i18n::t;

use crate::RootView;
use crate::components::dashboard::{
    BalanceHeroCard, CategorySpendingCard, GoalsProgressCard, LoansPlansOverviewCard,
    RecentTransactionsCard, RecentTxMode, ScopeNetworkCard, WalletStrip, WalletStripVariant,
    WeeklyCashflowCard,
};
use crate::components::money::SmsPendingBanner;
use crate::components::quick_entry::QuickEntryMode;
use crate::hooks::use_mobile::viewport_width;
use crate::state::AppState;
use crate::theme::SemanticTheme;

use self::metrics::{DESKTOP_SIDEBAR_WIDTH_PX, DashboardLayoutTier, DashboardSnapshot};

pub struct DashboardScreen;

impl DashboardScreen {
    pub fn render(
        id: impl Into<ElementId>,
        state: &AppState,
        sms_pending_count: usize,
        theme: &SemanticTheme,
        window: &Window,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let raw_vw = viewport_width(window);
        let sidebar_w = if state.sidebar_open && raw_vw >= 768.0 {
            DESKTOP_SIDEBAR_WIDTH_PX
        } else {
            0.0
        };
        let content_width = if raw_vw > 0.0 {
            (raw_vw - sidebar_w - state.safe_area.left - state.safe_area.right).max(320.0)
        } else if gpui_kit::is_mobile() {
            375.0
        } else {
            1200.0
        };

        let tier = DashboardLayoutTier::from_content_width(content_width);
        let is_mobile = tier.is_mobile();
        let pad = px(tier.outer_padding_px());
        let gap = px(tier.grid_gap_px());
        let now = chrono::Utc::now();
        let snap = DashboardSnapshot::compute(state, now);
        let locale = state.locale;

        let cashflow_sub = t(locale, "dashboard.weekly_cash_flow_sub")
            .replace("{month}", &snap.cashflow_month_name);

        let view_income = cx.entity().clone();
        let view_expense = cx.entity().clone();
        let balance_card = BalanceHeroCard::render_interactive(
            "dash-hero",
            &snap.balance_hero,
            None,
            false,
            is_mobile,
            theme,
            Some(Box::new(move |_, window, cx| {
                view_income.update(cx, |this, cx| {
                    this.open_money_entry(QuickEntryMode::Income, window, cx);
                });
            })),
            Some(Box::new(move |_, window, cx| {
                view_expense.update(cx, |this, cx| {
                    this.open_money_entry(QuickEntryMode::Expense, window, cx);
                });
            })),
        );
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

        let tx_mode = if snap.is_family {
            RecentTxMode::DetailedWithAvatar
        } else {
            RecentTxMode::CompactWithFilter(state.dashboard_tx_filter)
        };
        let recent_txs_card = RecentTransactionsCard::render(
            "dash-recent-txs",
            &snap.recent_transactions,
            tx_mode,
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
            "dash-wallets",
            &snap.wallets,
            wallet_variant,
            tier,
            state.can_create_wallet(),
            locale,
            theme,
            cx,
        );

        let spending_card = CategorySpendingCard::render(
            "dash-category-spending-pie",
            &snap.total_spent_compact,
            &snap.spending_categories,
            locale,
            is_mobile,
            theme,
        );

        let loans_card = LoansPlansOverviewCard::render(
            "dash-loans-plans",
            &snap.loans_title,
            &snap.payments_box,
            &snap.loans_box,
            snap.expense_ratio_pct,
            snap.income_ratio_pct,
            locale,
            is_mobile,
            theme,
            cx,
        );

        let network_card = ScopeNetworkCard::render(
            "dash-scope-network",
            &snap.scope_network,
            locale,
            is_mobile,
            theme,
            cx,
        );

        let mut content = div()
            .w_full()
            .max_w(px(1440.0))
            .flex()
            .flex_col()
            .gap(gap)
            .children(SmsPendingBanner::render(
                "dash-sms-pending-banner",
                sms_pending_count,
                locale,
                theme,
                cx,
            ));

        if is_mobile {
            content = content
                .child(balance_card)
                .child(cashflow_card)
                .child(recent_txs_card)
                .child(wallet_strip);

            if snap.is_family {
                content = content
                    .child(spending_card)
                    .child(loans_card)
                    .child(GoalsProgressCard::render(
                        "dash-goals",
                        &snap.goals,
                        locale,
                        true,
                        theme,
                        cx,
                    ))
                    .child(network_card);
            } else {
                content = content
                    .child(loans_card)
                    .child(spending_card)
                    .child(network_card);
            }
        } else {
            // Tablet & Desktop Bento Layout
            content = content
                // Row 1: Balance Hero | Income vs Expense Chart
                .child(
                    div()
                        .w_full()
                        .grid()
                        .grid_cols(2)
                        .gap(gap)
                        .child(balance_card)
                        .child(cashflow_card),
                )
                // Row 2: Full-width Wallets / Custody Breakdown Grid
                .child(wallet_strip)
                // Row 3: Recent Transactions | Spending by Category
                .child(
                    div()
                        .w_full()
                        .grid()
                        .grid_cols(2)
                        .gap(gap)
                        .child(recent_txs_card)
                        .child(spending_card),
                );

            if snap.is_family {
                content = content
                    // Row 4: Loans & Future Plans | Future Plans & Saving
                    .child(
                        div()
                            .w_full()
                            .grid()
                            .grid_cols(2)
                            .gap(gap)
                            .child(loans_card)
                            .child(GoalsProgressCard::render(
                                "dash-goals",
                                &snap.goals,
                                locale,
                                false,
                                theme,
                                cx,
                            )),
                    )
                    // Row 5: Full-width Family Members Card
                    .child(network_card);
            } else {
                content = content
                    // Row 4: Personal Loans & Future Plans | Families Card
                    .child(
                        div()
                            .w_full()
                            .grid()
                            .grid_cols(2)
                            .gap(gap)
                            .child(loans_card)
                            .child(network_card),
                    );
            }
        }

        div()
            .id(id)
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .pt(pad)
            .pb(pad + state.safe_area.total_bottom_px())
            .pl(pad + state.safe_area.left_px())
            .pr(pad + state.safe_area.right_px())
            .bg(theme.bg_canvas)
            .font_family(theme.font_family)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(content),
            )
    }
}
