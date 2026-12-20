//! Recurring sub-tab under Commit (`MoneyTab::Commit` -> `CommitSubTab::Recurring`).
//! Clicking a rule row opens the dedicated detail & payment history page (`RecurringDetailView`).

use std::rc::Rc;

use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use umuryango_core_domain::models::{RecurringPaymentTiming, TransactionType};
use umuryango_i18n::{Locale, t, t_args};

use super::commit_tab::render_card_add_pill;
use super::recurring_metrics::RecurringRuleStatus;
use crate::RootView;
use crate::common::{Button, ButtonSize, ButtonVariant};
use crate::components::icon::AppIcon;
use crate::components::money::{SearchFilterBar, SearchFilterMenuItem};
use crate::screens::transactions::inputs::MoneyScreenInputs;
use crate::screens::transactions::metrics::{MoneyPageSnapshot, RecurringItem};
use crate::state::{ActiveModal, AppState, MoneyRecurringFilter};
use crate::theme::SemanticTheme;

pub fn render_recurring_subtab(
    snap: &MoneyPageSnapshot,
    state: &AppState,
    inputs: &MoneyScreenInputs,
    is_mobile: bool,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let locale = state.locale;
    let pad = if is_mobile { 16.0 } else { 20.0 };
    let active_filter = state.money_recurring_filter;

    let menu_items = vec![
        SearchFilterMenuItem {
            id: "rec-filter-all".to_string(),
            label: t(locale, "money_page.filter_all"),
            checked: active_filter == MoneyRecurringFilter::All,
            icon: None,
            separator_before: false,
            on_select: Rc::new(|this, _, cx| {
                this.set_money_recurring_filter(MoneyRecurringFilter::All, cx);
            }),
        },
        SearchFilterMenuItem {
            id: "rec-filter-income".to_string(),
            label: t(locale, "money_page.legend_income"),
            checked: active_filter == MoneyRecurringFilter::Income,
            icon: Some(AppIcon::Income),
            separator_before: false,
            on_select: Rc::new(|this, _, cx| {
                this.set_money_recurring_filter(MoneyRecurringFilter::Income, cx);
            }),
        },
        SearchFilterMenuItem {
            id: "rec-filter-expense".to_string(),
            label: t(locale, "money_page.legend_expenses"),
            checked: active_filter == MoneyRecurringFilter::Expense,
            icon: Some(AppIcon::Expense),
            separator_before: false,
            on_select: Rc::new(|this, _, cx| {
                this.set_money_recurring_filter(MoneyRecurringFilter::Expense, cx);
            }),
        },
        SearchFilterMenuItem {
            id: "rec-filter-active".to_string(),
            label: t(locale, "money_page.filter_active"),
            checked: active_filter == MoneyRecurringFilter::Active,
            icon: Some(AppIcon::Check),
            separator_before: true,
            on_select: Rc::new(|this, _, cx| {
                this.set_money_recurring_filter(MoneyRecurringFilter::Active, cx);
            }),
        },
        SearchFilterMenuItem {
            id: "rec-filter-paused".to_string(),
            label: t(locale, "money_page.filter_paused"),
            checked: active_filter == MoneyRecurringFilter::Paused,
            icon: None,
            separator_before: false,
            on_select: Rc::new(|this, _, cx| {
                this.set_money_recurring_filter(MoneyRecurringFilter::Paused, cx);
            }),
        },
    ];

    let mut card = div()
        .id("money-commit-recurring-card")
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
                        .child(t(locale, "money_page.subtab_recurring")),
                )
                .child(render_card_add_pill(
                    "money-recurring-add-btn",
                    t(locale, "money_page.add_short_btn"),
                    theme,
                    cx,
                    |this, window, cx| {
                        this.open_modal(ActiveModal::AddRecurring, window, cx);
                    },
                )),
        )
        .child(SearchFilterBar::render(
            "money-recurring-search-bar",
            &inputs.recurring_search,
            state.money_filter_menu_open,
            menu_items,
            theme,
            cx,
        ));

    if snap.recurring_items.is_empty() {
        card = card.child(
            div()
                .w_full()
                .py(px(20.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child(t(locale, "money_page.recurring_empty")),
                )
                .child(
                    Button::new("money-recurring-empty-add")
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::Xs)
                        .icon_start(AppIcon::Add)
                        .label(t(locale, "money_page.new_recurring_title"))
                        .theme(theme)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_modal(ActiveModal::AddRecurring, window, cx);
                        })),
                ),
        );
    } else {
        let mut list = div().w_full().flex().flex_col();
        for (idx, item) in snap.recurring_items.iter().enumerate() {
            if idx > 0 {
                list = list.child(
                    div()
                        .w_full()
                        .h(px(1.0))
                        .bg(theme.border_subtle.opacity(0.65)),
                );
            }
            list = list.child(render_recurring_row(item, locale, theme, cx));
        }
        card = card.child(list);
    }

    card
}

fn render_recurring_row(
    item: &RecurringItem,
    locale: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let rule_id = item.rule_id;
    let amount_color = match item.tx_type {
        TransactionType::Income => theme.income_color,
        TransactionType::Expense => theme.expense_color,
        TransactionType::Handover => theme.warning_color,
    };

    let status_color = match item.status {
        RecurringRuleStatus::Overdue { .. } => theme.expense_color,
        RecurringRuleStatus::DueToday => theme.warning_color,
        RecurringRuleStatus::Upcoming { .. } => theme.income_color,
        RecurringRuleStatus::Paused => theme.text_muted,
    };

    let timing_badge =
        item.last_timing
            .zip(item.last_timing_badge.as_ref())
            .map(|(timing, label)| {
                let color = match timing {
                    RecurringPaymentTiming::Early { .. } => theme.income_color,
                    RecurringPaymentTiming::OnTime => theme.primary_hover,
                    RecurringPaymentTiming::Late { .. } => theme.expense_color,
                };
                div()
                    .flex_shrink_0()
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(theme.radius_sm())
                    .bg(color.opacity(0.14))
                    .border_1()
                    .border_color(color.opacity(0.38))
                    .text_size(px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color)
                    .child(label.clone())
            });

    let mut meta_text = item.subtitle.clone();
    if item.payments_count > 0 {
        let count_str = item.payments_count.to_string();
        meta_text.push_str(" · ");
        meta_text.push_str(&t_args(
            locale,
            "money_page.recurring_payments_summary",
            &[("count", &count_str)],
        ));
    }

    div()
        .id(format!("recurring-row-{rule_id}"))
        .w_full()
        .py(px(10.0))
        .px(px(6.0))
        .rounded(theme.radius_md())
        .cursor_pointer()
        .hover(|s| s.bg(theme.bg_canvas.opacity(0.7)))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.open_recurring_detail(rule_id, cx);
        }))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(if item.is_active {
                                    theme.text_primary
                                } else {
                                    theme.text_muted
                                })
                                .child(item.title.clone()),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(theme.radius_sm())
                                .bg(status_color.opacity(0.14))
                                .border_1()
                                .border_color(status_color.opacity(0.38))
                                .text_size(px(10.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(status_color)
                                .child(item.status_badge.clone()),
                        )
                        .children(timing_badge),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(amount_color)
                        .child(item.amount_text.clone()),
                ),
        )
        .children(item.recipient_summary.as_ref().map(|recip| {
            div()
                .w_full()
                .truncate()
                .text_size(px(11.0))
                .text_color(theme.text_secondary)
                .child(format!("→ {recip}"))
        }))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .text_size(px(11.0))
                        .text_color(theme.text_muted)
                        .child(meta_text),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .child(
                            div()
                                .id(format!("recurring-pay-{rule_id}"))
                                .cursor_pointer()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.income_color)
                                .hover(|s| s.text_color(theme.text_primary))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.open_pay_recurring_modal(rule_id, window, cx);
                                }))
                                .child(t(locale, "money_page.recurring_pay_btn")),
                        )
                        .child(
                            div()
                                .id(format!("recurring-edit-{rule_id}"))
                                .cursor_pointer()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.primary_hover)
                                .hover(|s| s.text_color(theme.text_primary))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.open_edit_recurring_modal(rule_id, window, cx);
                                }))
                                .child(t(locale, "money_page.recurring_edit_btn")),
                        )
                        .child(
                            div()
                                .id(format!("recurring-toggle-{rule_id}"))
                                .cursor_pointer()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_muted)
                                .hover(|s| s.text_color(theme.text_primary))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_recurring_rule_active(rule_id, cx);
                                }))
                                .child(if item.is_active {
                                    t(locale, "money_page.recurring_pause")
                                } else {
                                    t(locale, "money_page.recurring_resume")
                                }),
                        )
                        .child(
                            div()
                                .id(format!("recurring-delete-{rule_id}"))
                                .cursor_pointer()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.expense_color.opacity(0.85))
                                .hover(|s| s.text_color(theme.expense_color))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.delete_recurring_rule(rule_id, cx);
                                }))
                                .child(t(locale, "categories.delete_action")),
                        ),
                ),
        )
}
