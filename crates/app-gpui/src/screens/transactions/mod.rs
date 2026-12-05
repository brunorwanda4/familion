//! Unified Money page (`Screen::Transactions`) supporting both Family and Personal scopes
//! across Mobile (single-column stack) and Tablet/Desktop (2-column bento grid).
//!
//! 4 primary tabs (`Overview | Cash Flow | Commit | Savings`), with secondary Commit tabs
//! (`Loans & Debts | Handovers | Recurring`) and an overlay Categories Management modal.

pub mod cashflow_tab;
pub mod categories;
pub mod commit_tab;
pub mod inputs;
pub mod metrics;
pub mod overview_tab;
pub mod savings_tab;

use chrono::Utc;
use gpui_kit::{
    Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use umuryango_i18n::t;

use crate::RootView;
use crate::common::{
    Button, ButtonSize, DialogContent, DialogHeader, DialogOverlay, DialogPortal, DialogTitle,
};
use crate::components::dashboard::BalanceHeroCard;
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::components::money::{MoneyCategoryInputs, PeriodDropdown, SegmentedTabBar};
use crate::components::quick_entry::QuickEntryMode;
use crate::hooks::use_mobile::viewport_width;
use crate::screens::dashboard::formatters::{DESKTOP_SIDEBAR_WIDTH_PX, DashboardLayoutTier};
use crate::state::{AppState, MoneyTab};
use crate::theme::SemanticTheme;

use self::cashflow_tab::render_cashflow_tab;
use self::categories::render_categories_tab;
use self::commit_tab::render_commit_tab;
use self::inputs::MoneyScreenInputs;
use self::metrics::MoneyPageSnapshot;
use self::overview_tab::render_overview_tab;
use self::savings_tab::render_savings_tab;

pub struct TransactionsScreen;

impl TransactionsScreen {
    pub fn render(
        id: impl Into<ElementId>,
        state: &AppState,
        inputs: &MoneyScreenInputs,
        category_inputs: &MoneyCategoryInputs,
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
        let locale = state.locale;
        let snap = MoneyPageSnapshot::compute(state, Utc::now());

        let tab_labels = [
            t(locale, "money_page.tab_overview"),
            t(locale, "money_page.tab_cashflow"),
            t(locale, "money_page.tab_commit"),
            t(locale, "money_page.tab_savings"),
        ];

        let primary_tabs = SegmentedTabBar::render(
            "money-primary-tabs",
            &tab_labels,
            state.money_tab.to_index(),
            theme,
            cx,
            |idx, this, _, cx| {
                this.set_money_tab(MoneyTab::from_index(idx), cx);
            },
        );

        let view_income = cx.entity().clone();
        let view_expense = cx.entity().clone();
        let hero_card = BalanceHeroCard::render_interactive(
            "money-hero",
            &snap.balance_hero,
            Some(&snap.period_badge_text),
            true,
            is_mobile,
            theme,
            Some(Box::new(move |_, window, cx| {
                view_income.update(cx, |this, cx| {
                    this.open_quick_entry_with_mode(QuickEntryMode::Income, window, cx);
                });
            })),
            Some(Box::new(move |_, window, cx| {
                view_expense.update(cx, |this, cx| {
                    this.open_quick_entry_with_mode(QuickEntryMode::Expense, window, cx);
                });
            })),
        );

        let active_tab_content = match state.money_tab {
            MoneyTab::Overview => {
                render_overview_tab(&snap, state, tier, theme, cx).into_any_element()
            }
            MoneyTab::CashFlow => {
                render_cashflow_tab(&snap, state, inputs, is_mobile, theme, cx).into_any_element()
            }
            MoneyTab::Commit => {
                render_commit_tab(&snap, state, inputs, is_mobile, theme, cx).into_any_element()
            }
            MoneyTab::Savings => {
                render_savings_tab(&snap, state, is_mobile, theme, cx).into_any_element()
            }
        };

        let mut content = div().w_full().max_w(px(1440.0)).flex().flex_col().gap(gap);

        if !is_mobile {
            content = content.child(Self::render_desktop_header(state, &snap, theme, cx));
        }

        content = content
            .child(hero_card)
            .child(primary_tabs)
            .child(active_tab_content);

        let mut root = div()
            .id(id)
            .flex_1()
            .h_full()
            .overflow_y_scroll()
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
            );

        if state.show_categories_sheet {
            root = root.child(Self::render_categories_sheet(
                state,
                category_inputs,
                snap.is_family,
                is_mobile,
                theme,
                cx,
            ));
        }

        root
    }

    fn render_desktop_header(
        state: &AppState,
        snap: &MoneyPageSnapshot,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let locale = state.locale;
        let page_title = if snap.is_family {
            t(locale, "money_page.family_title")
        } else {
            t(locale, "money_page.personal_title")
        };
        let page_subtitle = if snap.is_family {
            t(locale, "money_page.family_subtitle")
        } else {
            t(locale, "money_page.personal_subtitle")
        };

        div()
            .w_full()
            .flex()
            .flex_row()
            .flex_wrap()
            .justify_between()
            .items_center()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_primary)
                            .child(page_title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(page_subtitle),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .child(PeriodDropdown::render(
                        "money-desktop-period",
                        state,
                        true,
                        theme,
                        cx,
                    ))
                    .child(
                        Button::new("money-desktop-manage-categories")
                            .outline()
                            .size(ButtonSize::Sm)
                            .icon_start(AppIcon::Transactions)
                            .label(t(locale, "money_page.manage_categories_btn"))
                            .theme(theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_show_categories_sheet(true, cx);
                            })),
                    )
                    .children(snap.is_family.then(|| {
                        Button::new("money-desktop-handover")
                            .outline()
                            .size(ButtonSize::Sm)
                            .icon_start(AppIcon::Handover)
                            .label(t(locale, "dashboard.handover_btn"))
                            .theme(theme)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_quick_handover(window, cx);
                            }))
                    }))
                    .child(
                        Button::new("money-desktop-add-income")
                            .outline()
                            .size(ButtonSize::Sm)
                            .icon_start(AppIcon::Income)
                            .label(t(locale, "money_page.add_income_btn"))
                            .theme(theme)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_money_entry(QuickEntryMode::Income, window, cx);
                            })),
                    )
                    .child(
                        Button::new("money-desktop-log-expense")
                            .size(ButtonSize::Sm)
                            .icon_start(AppIcon::Add)
                            .label(t(locale, "money_page.log_expense_btn"))
                            .theme(theme)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_money_entry(QuickEntryMode::Expense, window, cx);
                            })),
                    ),
            )
    }

    fn render_categories_sheet(
        state: &AppState,
        category_inputs: &MoneyCategoryInputs,
        is_family: bool,
        is_mobile: bool,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let locale = state.locale;
        let view_for_close = cx.entity().clone();

        DialogPortal::new().priority(18).child(
            DialogOverlay::new("money-categories-overlay")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_show_categories_sheet(false, cx);
                }))
                .child(
                    DialogContent::new("money-categories-dialog")
                        .show_close_button(true)
                        .on_close(move |_window, cx| {
                            view_for_close.update(cx, |this, cx| {
                                this.set_show_categories_sheet(false, cx);
                            });
                        })
                        .w(px(if is_mobile { 360.0 } else { 880.0 }))
                        .max_h(px(660.0))
                        .gap(px(14.0))
                        .theme(theme)
                        .child(
                            DialogHeader::new().pr(px(40.0)).child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(app_icon(
                                        AppIcon::Transactions,
                                        IconSize::Md,
                                        IconTone::AccentPrimary,
                                        theme,
                                    ))
                                    .child(
                                        DialogTitle::new(t(
                                            locale,
                                            "money_page.manage_categories_btn",
                                        ))
                                        .text_base()
                                        .theme(theme),
                                    ),
                            ),
                        )
                        .child(
                            div()
                                .id("money-categories-sheet-scroll")
                                .w_full()
                                .flex_1()
                                .min_h(px(0.0))
                                .overflow_y_scroll()
                                .child(render_categories_tab(
                                    state,
                                    category_inputs,
                                    is_family,
                                    is_mobile,
                                    theme,
                                    cx,
                                )),
                        ),
                ),
        )
    }
}
