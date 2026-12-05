//! Commit tab for the Money page (`Screen::Transactions`) with 3 sub-tabs:
//! - Loans & Debts
//! - Handovers
//! - Recurring

use std::rc::Rc;

use gpui_kit::{
    Context, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use umuryango_core_domain::models::TransactionType;
use umuryango_i18n::{Locale, t};

use crate::RootView;
use crate::common::{
    Button, ButtonSize, ButtonVariant, PresetRadius, ProgressIndicator, ProgressTrack,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::components::money::{
    SearchFilterBar, SearchFilterMenuItem, SegmentedTabBar, SummaryHighlightBanner,
};
use crate::screens::transactions::inputs::MoneyScreenInputs;
use crate::screens::transactions::metrics::{
    CommitLoanItem, HandoverItem, MoneyPageSnapshot, RecurringItem,
};
use crate::state::{
    ActiveModal, AppState, CommitSubTab, MoneyLoanFilter, MoneyRecurringFilter, Screen,
};
use crate::theme::SemanticTheme;

pub fn render_commit_tab(
    snap: &MoneyPageSnapshot,
    state: &AppState,
    inputs: &MoneyScreenInputs,
    is_mobile: bool,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let locale = state.locale;
    let labels = [
        t(locale, "money_page.subtab_loans"),
        t(locale, "money_page.subtab_handovers"),
        t(locale, "money_page.subtab_recurring"),
    ];

    let sub_nav = SegmentedTabBar::render(
        "money-commit-subtabs",
        &labels,
        state.commit_sub_tab.to_index(),
        theme,
        cx,
        |idx, this, _, cx| {
            this.set_commit_sub_tab(CommitSubTab::from_index(idx), cx);
        },
    );

    let body = match state.commit_sub_tab {
        CommitSubTab::Loans => {
            render_loans_subtab(snap, state, inputs, is_mobile, theme, cx).into_any_element()
        }
        CommitSubTab::Handovers => {
            render_handovers_subtab(snap, state, inputs, is_mobile, theme, cx).into_any_element()
        }
        CommitSubTab::Recurring => {
            render_recurring_subtab(snap, state, inputs, is_mobile, theme, cx).into_any_element()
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

fn render_card_add_pill<F>(
    id: &'static str,
    label: String,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
    on_click: F,
) -> impl IntoElement
where
    F: Fn(&mut RootView, &mut Window, &mut Context<RootView>) + 'static,
{
    div()
        .id(id)
        .flex_shrink_0()
        .px(px(12.0))
        .py(px(6.0))
        .rounded(PresetRadius::FULL)
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_subtle)
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(5.0))
        .hover(|s| s.border_color(theme.primary.opacity(0.75)))
        .on_click(cx.listener(move |this, _, window, cx| {
            on_click(this, window, cx);
        }))
        .child(app_icon(
            AppIcon::Add,
            IconSize::Xs,
            IconTone::Default,
            theme,
        ))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_primary)
                .child(label),
        )
}

fn render_loans_subtab(
    snap: &MoneyPageSnapshot,
    state: &AppState,
    inputs: &MoneyScreenInputs,
    is_mobile: bool,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let locale = state.locale;
    let pad = if is_mobile { 16.0 } else { 20.0 };
    let active_filter = state.money_loan_filter;
    let accent_cycle = [theme.income_color, theme.warning_color, theme.primary_hover];

    let menu_items = vec![
        SearchFilterMenuItem {
            id: "loans-filter-all".to_string(),
            label: t(locale, "money_page.filter_all"),
            checked: active_filter == MoneyLoanFilter::All,
            icon: None,
            separator_before: false,
            on_select: Rc::new(|this, _, cx| {
                this.set_money_loan_filter(MoneyLoanFilter::All, cx);
            }),
        },
        SearchFilterMenuItem {
            id: "loans-filter-lent".to_string(),
            label: t(locale, "loans.lent_out_title"),
            checked: active_filter == MoneyLoanFilter::Lent,
            icon: Some(AppIcon::ArrowUp),
            separator_before: false,
            on_select: Rc::new(|this, _, cx| {
                this.set_money_loan_filter(MoneyLoanFilter::Lent, cx);
            }),
        },
        SearchFilterMenuItem {
            id: "loans-filter-borrowed".to_string(),
            label: t(locale, "loans.borrowed_title"),
            checked: active_filter == MoneyLoanFilter::Borrowed,
            icon: Some(AppIcon::ArrowDown),
            separator_before: false,
            on_select: Rc::new(|this, _, cx| {
                this.set_money_loan_filter(MoneyLoanFilter::Borrowed, cx);
            }),
        },
        SearchFilterMenuItem {
            id: "loans-filter-active".to_string(),
            label: t(locale, "money_page.filter_active"),
            checked: active_filter == MoneyLoanFilter::Active,
            icon: None,
            separator_before: true,
            on_select: Rc::new(|this, _, cx| {
                this.set_money_loan_filter(MoneyLoanFilter::Active, cx);
            }),
        },
        SearchFilterMenuItem {
            id: "loans-filter-repaid".to_string(),
            label: t(locale, "money_page.filter_repaid"),
            checked: active_filter == MoneyLoanFilter::Repaid,
            icon: Some(AppIcon::Check),
            separator_before: false,
            on_select: Rc::new(|this, _, cx| {
                this.set_money_loan_filter(MoneyLoanFilter::Repaid, cx);
            }),
        },
    ];

    let mut card = div()
        .id("money-commit-loans-card")
        .w_full()
        .p(px(pad))
        .rounded(theme.radius_xl())
        .bg(theme.bg_surface)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        .gap(px(14.0))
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
                        .child(t(locale, "money_page.subtab_loans")),
                )
                .child(render_card_add_pill(
                    "money-loans-add-btn",
                    t(locale, "money_page.add_short_btn"),
                    theme,
                    cx,
                    |this, window, cx| {
                        this.open_modal(ActiveModal::AddLoan, window, cx);
                    },
                )),
        )
        .child(SearchFilterBar::render(
            "money-loans-search-bar",
            &inputs.loans_search,
            state.money_filter_menu_open,
            menu_items,
            theme,
            cx,
        ));

    if snap.commit_loans.is_empty() {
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
                        .child(t(locale, "money_page.loans_empty")),
                )
                .child(
                    Button::new("money-loans-empty-add")
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::Xs)
                        .icon_start(AppIcon::Add)
                        .label(t(locale, "loans.record_loan_btn"))
                        .theme(theme)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_modal(ActiveModal::AddLoan, window, cx);
                        })),
                ),
        );
    } else {
        card = card.child(div().w_full().flex().flex_col().gap(px(16.0)).children(
            snap.commit_loans.iter().enumerate().map(|(idx, loan)| {
                let accent = accent_cycle[idx % accent_cycle.len()];
                render_loan_row(idx, loan, state, accent, locale, theme, cx)
            }),
        ));
    }

    card.child(
        div()
            .id("money-loans-view-all")
            .w_full()
            .pt(px(8.0))
            .border_t_1()
            .border_color(theme.border_subtle.opacity(0.65))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.text_primary)
            .hover(|s| s.text_color(theme.primary_hover))
            .on_click(cx.listener(|this, _, _, cx| {
                this.select_screen(Screen::Loans, cx);
            }))
            .child(t(locale, "dashboard.view_all")),
    )
}

fn render_loan_row(
    idx: usize,
    loan: &CommitLoanItem,
    state: &AppState,
    accent: Hsla,
    locale: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loan_id = loan.loan_id;
    let counterparty_for_modal = loan.counterparty.clone();
    let remaining_decimal = state
        .loans
        .iter()
        .find(|l| l.id == loan_id)
        .map(|l| l.balance_remaining.max(rust_decimal::Decimal::ZERO))
        .unwrap_or(rust_decimal::Decimal::ZERO);

    div()
        .id(format!("money-loan-row-{idx}-{loan_id}"))
        .w_full()
        .flex()
        .flex_col()
        .gap(px(6.0))
        // Row 1: Counterparty + Remaining amount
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
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_primary)
                        .child(loan.counterparty.clone()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(accent)
                        .child(loan.amount_text.clone()),
                ),
        )
        // Row 2: Notes/due date + Direction badge text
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
                        .truncate()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child(loan.subtitle.clone()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child(loan.direction_label.clone()),
                ),
        )
        // Row 3: Repayment progress bar + percentage
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(
                    div().flex_1().min_w_0().child(
                        ProgressTrack::new()
                            .h(px(4.5))
                            .rounded(PresetRadius::FULL)
                            .bg(theme.bg_elevated)
                            .theme(theme)
                            .child(
                                ProgressIndicator::new(loan.progress_pct.clamp(0, 100) as f32)
                                    .color(accent)
                                    .rounded(PresetRadius::FULL)
                                    .theme(theme),
                            ),
                    ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text_muted)
                        .child(format!("{}%", loan.progress_pct.clamp(0, 100))),
                ),
        )
        // Row 4: Right-aligned Payment pill when loan is active & has balance
        .children(loan.can_repay.then(|| {
            div()
                .w_full()
                .pt(px(2.0))
                .flex()
                .flex_row()
                .justify_end()
                .child(
                    div()
                        .id(format!("money-loan-repay-{idx}-{loan_id}"))
                        .px(px(16.0))
                        .py(px(6.0))
                        .rounded(PresetRadius::FULL)
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(theme.border_subtle)
                        .cursor_pointer()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .hover(|s| s.border_color(theme.primary.opacity(0.75)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_modal(
                                ActiveModal::RepayLoan {
                                    loan_id,
                                    counterparty: counterparty_for_modal.clone(),
                                    remaining: remaining_decimal,
                                },
                                window,
                                cx,
                            );
                        }))
                        .child(t(locale, "money_page.payment_btn")),
                )
        }))
}

fn render_handovers_subtab(
    snap: &MoneyPageSnapshot,
    state: &AppState,
    inputs: &MoneyScreenInputs,
    is_mobile: bool,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let locale = state.locale;
    let pad = if is_mobile { 16.0 } else { 20.0 };

    let banner = SummaryHighlightBanner::render(
        &t(locale, "money_page.internal_handovers_caps"),
        &snap.handovers_total_text,
        &t(locale, "money_page.excl_income_exp_badge"),
        is_mobile,
        theme,
    );

    let mut menu_items = vec![SearchFilterMenuItem {
        id: "handovers-all".to_string(),
        label: t(locale, "money_page.filter_all"),
        checked: true,
        icon: None,
        separator_before: false,
        on_select: Rc::new(|_, _, cx| {
            cx.notify();
        }),
    }];
    if snap.is_family {
        menu_items.push(SearchFilterMenuItem {
            id: "handovers-add-action".to_string(),
            label: t(locale, "dashboard.handover_btn"),
            checked: false,
            icon: Some(AppIcon::Handover),
            separator_before: true,
            on_select: Rc::new(|this, window, cx| {
                this.open_quick_handover(window, cx);
            }),
        });
    }

    let mut card = div()
        .id("money-commit-handovers-card")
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
                        .child(t(locale, "money_page.subtab_handovers")),
                )
                .children(snap.is_family.then(|| {
                    render_card_add_pill(
                        "money-handovers-add-btn",
                        t(locale, "money_page.add_short_btn"),
                        theme,
                        cx,
                        |this, window, cx| {
                            this.open_quick_handover(window, cx);
                        },
                    )
                })),
        );

    if !snap.is_family && snap.commit_handovers.is_empty() {
        card = card.child(
            div()
                .w_full()
                .py(px(20.0))
                .flex()
                .items_center()
                .justify_center()
                .text_center()
                .text_xs()
                .text_color(theme.text_muted)
                .child(t(locale, "money_page.handovers_personal_hint")),
        );
    } else {
        card = card.child(SearchFilterBar::render(
            "money-handovers-search-bar",
            &inputs.handovers_search,
            state.money_filter_menu_open,
            menu_items,
            theme,
            cx,
        ));

        if snap.commit_handovers.is_empty() {
            card = card.child(
                div()
                    .w_full()
                    .py(px(20.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .text_color(theme.text_muted)
                    .child(t(locale, "money_page.handovers_empty")),
            );
        } else {
            let mut list = div().w_full().flex().flex_col();
            for (idx, h) in snap.commit_handovers.iter().enumerate() {
                if idx > 0 {
                    list = list.child(
                        div()
                            .w_full()
                            .h(px(1.0))
                            .bg(theme.border_subtle.opacity(0.65)),
                    );
                }
                list = list.child(render_handover_row(h, theme));
            }
            card = card.child(list);
        }
    }

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(banner)
        .child(card)
}

fn render_handover_row(item: &HandoverItem, theme: &SemanticTheme) -> impl IntoElement {
    div()
        .id(format!("handover-row-{}", item.tx_id))
        .w_full()
        .py(px(10.0))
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
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_primary)
                        .child(item.route_title.clone()),
                )
                .children(item.notes.as_ref().map(|notes| {
                    div()
                        .w_full()
                        .truncate()
                        .text_size(px(11.0))
                        .text_color(theme.text_muted)
                        .child(notes.clone())
                }))
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .text_size(px(11.0))
                        .text_color(theme.text_muted)
                        .child(item.wallet_time_subtitle.clone()),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(theme.warning_color)
                .child(item.amount_text.clone()),
        )
}

fn render_recurring_subtab(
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

    div()
        .id(format!("recurring-row-{rule_id}"))
        .w_full()
        .py(px(10.0))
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
                        .children((!item.is_active).then(|| {
                            div()
                                .flex_shrink_0()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(theme.radius_sm())
                                .bg(theme.bg_canvas)
                                .border_1()
                                .border_color(theme.border_subtle)
                                .text_size(px(10.0))
                                .text_color(theme.text_muted)
                                .child(t(locale, "money_page.recurring_paused_badge"))
                        })),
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
                        .child(item.subtitle.clone()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .id(format!("recurring-run-{rule_id}"))
                                .cursor_pointer()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.income_color)
                                .hover(|s| s.text_color(theme.text_primary))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.run_recurring_rule_now(rule_id, cx);
                                }))
                                .child(t(locale, "money_page.recurring_run_now")),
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
                                    this.delete_recurring_rule(rule_id, cx);
                                }))
                                .child(t(locale, "categories.delete_action")),
                        ),
                ),
        )
}
