//! Cash Flow tab for the Money page (`Screen::Transactions`) with 2 sub-tabs:
//! - Cash Flow (Income & Expenses searchable, filterable transaction ledger)
//! - Categories (Combined Income/Expense category share breakdown & category management)

use std::rc::Rc;

use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use umuryango_core_domain::models::TransactionType;
use umuryango_i18n::t;

use crate::RootView;
use crate::common::{Button, ButtonSize, ButtonVariant, PresetRadius};
use crate::components::dashboard::render_tx_item;
use crate::components::icon::AppIcon;
use crate::components::money::{
    MoneyCategoryInputs, SearchFilterBar, SearchFilterMenuItem, SegmentedTabBar,
};
use crate::screens::transactions::categories::render_categories_tab;
use crate::screens::transactions::inputs::MoneyScreenInputs;
use crate::screens::transactions::metrics::{CashFlowRowItem, MoneyPageSnapshot};
use crate::state::{AppState, CashFlowSubTab, MoneyCashflowFilter};
use crate::theme::SemanticTheme;

pub fn render_cashflow_tab(
    snap: &MoneyPageSnapshot,
    state: &AppState,
    inputs: &MoneyScreenInputs,
    category_inputs: &MoneyCategoryInputs,
    is_mobile: bool,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let locale = state.locale;
    let labels = [
        t(locale, "money_page.subtab_cashflow"),
        t(locale, "money_page.subtab_categories"),
    ];

    let sub_nav = SegmentedTabBar::render(
        "money-cashflow-subtabs",
        &labels,
        state.cashflow_sub_tab.to_index(),
        theme,
        cx,
        |idx, this, _, cx| {
            this.set_cashflow_sub_tab(CashFlowSubTab::from_index(idx), cx);
        },
    );

    let body = match state.cashflow_sub_tab {
        CashFlowSubTab::CashFlow => {
            render_all_cashflow_ledger(snap, state, inputs, is_mobile, theme, cx).into_any_element()
        }
        CashFlowSubTab::Categories => {
            render_categories_tab(state, category_inputs, snap.is_family, is_mobile, theme, cx)
                .into_any_element()
        }
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(sub_nav)
        .child(body)
}

fn render_all_cashflow_ledger(
    snap: &MoneyPageSnapshot,
    state: &AppState,
    inputs: &MoneyScreenInputs,
    is_mobile: bool,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let locale = state.locale;
    let pad = if is_mobile { 16.0 } else { 20.0 };
    let active_filter = state.money_cashflow_filter;

    let mut menu_items = vec![
        SearchFilterMenuItem {
            id: "cf-filter-all".to_string(),
            label: t(locale, "money_page.filter_all"),
            checked: active_filter == MoneyCashflowFilter::All,
            icon: None,
            separator_before: false,
            on_select: Rc::new(|this, _, cx| {
                this.set_money_cashflow_filter(MoneyCashflowFilter::All, cx);
            }),
        },
        SearchFilterMenuItem {
            id: "cf-filter-income".to_string(),
            label: t(locale, "money_page.legend_income"),
            checked: active_filter == MoneyCashflowFilter::Income,
            icon: Some(AppIcon::Income),
            separator_before: false,
            on_select: Rc::new(|this, _, cx| {
                this.set_money_cashflow_filter(MoneyCashflowFilter::Income, cx);
            }),
        },
        SearchFilterMenuItem {
            id: "cf-filter-expense".to_string(),
            label: t(locale, "money_page.legend_expenses"),
            checked: active_filter == MoneyCashflowFilter::Expense,
            icon: Some(AppIcon::Expense),
            separator_before: false,
            on_select: Rc::new(|this, _, cx| {
                this.set_money_cashflow_filter(MoneyCashflowFilter::Expense, cx);
            }),
        },
    ];

    if snap.is_family
        || snap
            .cashflow_rows
            .iter()
            .any(|r| r.item.tx_type == TransactionType::Handover)
    {
        menu_items.push(SearchFilterMenuItem {
            id: "cf-filter-handover".to_string(),
            label: t(locale, "money_page.subtab_handovers"),
            checked: active_filter == MoneyCashflowFilter::Handover,
            icon: Some(AppIcon::Handover),
            separator_before: false,
            on_select: Rc::new(|this, _, cx| {
                this.set_money_cashflow_filter(MoneyCashflowFilter::Handover, cx);
            }),
        });
    }

    menu_items.push(SearchFilterMenuItem {
        id: "cf-action-manage-categories".to_string(),
        label: t(locale, "money_page.manage_categories_btn"),
        checked: false,
        icon: Some(AppIcon::Transactions),
        separator_before: true,
        on_select: Rc::new(|this, _, cx| {
            this.open_money_categories_tab(cx);
        }),
    });

    menu_items.push(SearchFilterMenuItem {
        id: "cf-action-log-tx".to_string(),
        label: t(locale, "dashboard.quick_log_btn"),
        checked: false,
        icon: Some(AppIcon::Add),
        separator_before: false,
        on_select: Rc::new(|this, window, cx| {
            this.open_quick_entry(window, cx);
        }),
    });

    let mut card = div()
        .id("money-cashflow-card")
        .w_full()
        .p(px(pad))
        .rounded(theme.radius_xl())
        .bg(theme.bg_surface)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_primary)
                        .child(t(locale, "dashboard.recent_transactions_title")),
                )
                .children((active_filter != MoneyCashflowFilter::All).then(|| {
                    let chip_label = match active_filter {
                        MoneyCashflowFilter::Income => t(locale, "money_page.legend_income"),
                        MoneyCashflowFilter::Expense => t(locale, "money_page.legend_expenses"),
                        MoneyCashflowFilter::Handover => t(locale, "money_page.subtab_handovers"),
                        MoneyCashflowFilter::All => String::new(),
                    };
                    div()
                        .flex_shrink_0()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(PresetRadius::FULL)
                        .bg(theme.primary.opacity(0.14))
                        .border_1()
                        .border_color(theme.primary.opacity(0.45))
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.primary_hover)
                        .child(chip_label)
                })),
        )
        .child(SearchFilterBar::render(
            "money-cashflow-search-bar",
            &inputs.cashflow_search,
            state.money_filter_menu_open,
            menu_items,
            theme,
            cx,
        ));

    if snap.cashflow_rows.is_empty() {
        card = card.child(
            div()
                .w_full()
                .py(px(24.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child(t(locale, "money_page.no_matching_entries")),
                )
                .child(
                    Button::new("money-cashflow-empty-log")
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::Xs)
                        .icon_start(AppIcon::Add)
                        .label(t(locale, "dashboard.quick_log_btn"))
                        .theme(theme)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_quick_entry(window, cx);
                        })),
                ),
        );
    } else {
        let mut list = div().w_full().flex().flex_col();
        for (idx, row) in snap.cashflow_rows.iter().enumerate() {
            if idx > 0 {
                list = list.child(
                    div()
                        .w_full()
                        .h(px(1.0))
                        .bg(theme.border_subtle.opacity(0.65)),
                );
            }
            list = list.child(render_cashflow_row(row, snap.is_family, locale, theme, cx));
        }
        card = card.child(list);
    }

    card
}

fn render_cashflow_row(
    row: &CashFlowRowItem,
    is_family: bool,
    locale: umuryango_i18n::Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let tx_id = row.tx_id;
    let can_edit = row.can_edit;
    let can_delete = row.can_delete;

    let mut wrapper = div()
        .id(format!("cf-tx-row-{tx_id}"))
        .w_full()
        .flex()
        .flex_col()
        .child(render_tx_item(&row.item, is_family, theme));

    if can_edit || can_delete {
        let mut actions = div()
            .w_full()
            .pb(px(8.0))
            .flex()
            .flex_row()
            .items_center()
            .justify_end()
            .gap(px(12.0));

        if can_edit {
            actions = actions.child(
                div()
                    .id(format!("cf-tx-edit-{tx_id}"))
                    .cursor_pointer()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text_muted)
                    .hover(|s| s.text_color(theme.text_primary))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_edit_money_entry(tx_id, window, cx);
                    }))
                    .child(t(locale, "money_page.action_update")),
            );
        }

        if can_delete {
            actions = actions.child(
                div()
                    .id(format!("cf-tx-del-{tx_id}"))
                    .cursor_pointer()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.expense_color.opacity(0.85))
                    .hover(|s| s.text_color(theme.expense_color))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.delete_money_entry(tx_id, cx);
                    }))
                    .child(t(locale, "money_page.action_remove")),
            );
        }

        wrapper = wrapper.child(actions);
    }

    wrapper
}
