//! Dedicated Recurring Rule Detail & Payment History Page (`Screen::Transactions`
//! when `state.selected_recurring_rule_id` is `Some(rule_id)`).

use chrono::Utc;
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, Window, div, px,
};
use umuryango_core_domain::models::{RecurringPaymentTiming, TransactionType};
use umuryango_i18n::{Locale, t};
use uuid::Uuid;

use super::recurring_metrics::{
    RecurringDetailSnapshot, RecurringPaymentItem, RecurringRuleStatus,
};
use crate::RootView;
use crate::common::{
    Badge, Button, ButtonSize, ButtonVariant, Empty, EmptyDescription, EmptyHeader, EmptyMedia,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::hooks::use_mobile::is_mobile;
use crate::state::AppState;
use crate::theme::SemanticTheme;

pub struct RecurringDetailView;

impl RecurringDetailView {
    pub fn render(
        id: &'static str,
        state: &AppState,
        rule_id: Uuid,
        theme: &SemanticTheme,
        window: &Window,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let mobile = is_mobile(window);
        let pad = if mobile { 14.0 } else { 24.0 };
        let gap = if mobile { 12.0 } else { 16.0 };
        let loc = state.locale;
        let today = Utc::now().date_naive();

        let Some(snap) = RecurringDetailSnapshot::compute(state, rule_id, today) else {
            return render_not_found(id, state, mobile, pad, loc, theme, cx).into_any_element();
        };

        let mut content = div()
            .w_full()
            .max_w(px(960.0))
            .mx_auto()
            .flex()
            .flex_col()
            .gap(px(gap));

        if !mobile {
            content = content.child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        Button::new("recurring-detail-back-btn")
                            .variant(ButtonVariant::Outline)
                            .size(ButtonSize::Sm)
                            .icon_start(AppIcon::ArrowLeft)
                            .label(t(loc, "money_page.recurring_back_to_list"))
                            .theme(theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_recurring_detail(cx);
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text_muted)
                            .child(t(loc, "money_page.recurring_detail_title")),
                    ),
            );
        }

        content = content
            .child(render_hero_card(&snap, mobile, loc, theme, cx))
            .child(render_kpi_grid(&snap, mobile, loc, theme))
            .child(render_history_card(&snap, mobile, loc, theme));

        div()
            .id(id)
            .flex_1()
            .h_full()
            .pt(px(pad))
            .pb(px(24.0) + state.safe_area.total_bottom_px())
            .pl(px(pad) + state.safe_area.left_px())
            .pr(px(pad) + state.safe_area.right_px())
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .bg(theme.bg_canvas)
            .font_family(theme.font_family)
            .child(content)
            .into_any_element()
    }
}

fn render_not_found(
    id: &'static str,
    state: &AppState,
    mobile: bool,
    pad: f32,
    loc: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_1()
        .h_full()
        .pt(px(pad))
        .pb(px(24.0) + state.safe_area.total_bottom_px())
        .pl(px(pad) + state.safe_area.left_px())
        .pr(px(pad) + state.safe_area.right_px())
        .overflow_y_scroll()
        .bg(theme.bg_canvas)
        .font_family(theme.font_family)
        .child(
            div().w_full().max_w(px(640.0)).mx_auto().child(
                Empty::new()
                    .bordered(true)
                    .p(px(if mobile { 20.0 } else { 32.0 }))
                    .rounded(theme.radius_xl())
                    .bg(theme.bg_surface)
                    .theme(theme)
                    .child(
                        EmptyHeader::new()
                            .child(EmptyMedia::from_icon(AppIcon::SyncPending).theme(theme))
                            .child(
                                EmptyDescription::new(t(loc, "money_page.recurring_not_found"))
                                    .theme(theme),
                            ),
                    )
                    .child(
                        Button::new("recurring-not-found-back-btn")
                            .size(ButtonSize::Sm)
                            .icon_start(AppIcon::ArrowLeft)
                            .label(t(loc, "money_page.recurring_back_to_list"))
                            .theme(theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_recurring_detail(cx);
                            })),
                    ),
            ),
        )
}

fn render_hero_card(
    snap: &RecurringDetailSnapshot,
    mobile: bool,
    loc: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let pad = if mobile { 16.0 } else { 20.0 };
    let rule_id = snap.rule_id;
    let amount_color = match snap.tx_type {
        TransactionType::Income => theme.income_color,
        TransactionType::Expense => theme.expense_color,
        TransactionType::Handover => theme.warning_color,
    };
    let status_color = match snap.status {
        RecurringRuleStatus::Overdue { .. } => theme.expense_color,
        RecurringRuleStatus::DueToday => theme.warning_color,
        RecurringRuleStatus::Upcoming { .. } => theme.income_color,
        RecurringRuleStatus::Paused => theme.text_muted,
    };

    let wallet_title = if snap.tx_type == TransactionType::Expense {
        t(loc, "money_page.recurring_source_wallet_label")
    } else {
        t(loc, "money_page.recurring_income_wallet_label")
    };

    let mut meta_items = div()
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(12.0))
        .child(meta_pill(
            AppIcon::Calendar,
            t(loc, "money_page.recurring_next_due_label"),
            snap.next_due_text.clone(),
            theme,
        ))
        .child(meta_pill(
            AppIcon::PersonalWallet,
            wallet_title,
            snap.wallet_label.clone(),
            theme,
        ));

    if let Some(person) = snap.recipient_person_label.as_ref() {
        meta_items = meta_items.child(meta_pill(
            AppIcon::User,
            t(loc, "money_page.recurring_recipient_person_label"),
            person.clone(),
            theme,
        ));
    }
    if let Some(rwallet) = snap.recipient_wallet_label.as_ref() {
        meta_items = meta_items.child(meta_pill(
            AppIcon::MobileMoney,
            t(loc, "money_page.recurring_recipient_wallet_label"),
            rwallet.clone(),
            theme,
        ));
    }

    div()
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
                .flex_wrap()
                .items_start()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_lg()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.text_primary)
                                        .child(snap.title.clone()),
                                )
                                .child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(theme.radius_md())
                                        .bg(status_color.opacity(0.16))
                                        .border_1()
                                        .border_color(status_color.opacity(0.42))
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(status_color)
                                        .child(snap.status_label.clone()),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_muted)
                                .child(format!("{} · {}", snap.frequency_label, snap.category)),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(amount_color)
                        .child(snap.amount_text.clone()),
                ),
        )
        .child(meta_items)
        .child(
            div()
                .w_full()
                .pt(px(4.0))
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .child(
                    Button::new("recurring-detail-pay-btn")
                        .size(ButtonSize::Sm)
                        .icon_start(AppIcon::Check)
                        .label(t(loc, "money_page.recurring_record_payment_btn"))
                        .theme(theme)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_pay_recurring_modal(rule_id, window, cx);
                        })),
                )
                .child(
                    Button::new("recurring-detail-edit-btn")
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::Sm)
                        .icon_start(AppIcon::Settings)
                        .label(t(loc, "money_page.recurring_edit_btn"))
                        .theme(theme)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_edit_recurring_modal(rule_id, window, cx);
                        })),
                )
                .child(
                    Button::new("recurring-detail-toggle-btn")
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::Sm)
                        .label(if snap.is_active {
                            t(loc, "money_page.recurring_pause")
                        } else {
                            t(loc, "money_page.recurring_resume")
                        })
                        .theme(theme)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_recurring_rule_active(rule_id, cx);
                        })),
                )
                .child(
                    Button::new("recurring-detail-delete-btn")
                        .variant(ButtonVariant::Destructive)
                        .size(ButtonSize::Sm)
                        .label(t(loc, "categories.delete_action"))
                        .theme(theme)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.delete_recurring_rule(rule_id, cx);
                        })),
                ),
        )
}

fn meta_pill(
    icon: AppIcon,
    label: String,
    value: String,
    theme: &SemanticTheme,
) -> impl IntoElement {
    div()
        .px(px(10.0))
        .py(px(8.0))
        .rounded(theme.radius_lg())
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_subtle.opacity(0.8))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .child(app_icon(icon, IconSize::Sm, IconTone::AccentPrimary, theme))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.text_muted)
                        .child(label),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child(value),
                ),
        )
}

fn render_kpi_grid(
    snap: &RecurringDetailSnapshot,
    mobile: bool,
    loc: Locale,
    theme: &SemanticTheme,
) -> impl IntoElement {
    let cols = if mobile { 2 } else { 4 };
    div()
        .w_full()
        .grid()
        .grid_cols(cols)
        .gap(px(10.0))
        .child(kpi_card(
            t(loc, "money_page.recurring_kpi_total_paid"),
            snap.total_paid_text.clone(),
            theme.text_primary,
            theme,
        ))
        .child(kpi_card(
            t(loc, "money_page.recurring_kpi_payments_count"),
            snap.payments_count_text.clone(),
            theme.text_primary,
            theme,
        ))
        .child(kpi_card(
            t(loc, "money_page.recurring_kpi_on_time_rate"),
            snap.on_time_rate_text.clone(),
            theme.income_color,
            theme,
        ))
        .child(kpi_card(
            t(loc, "money_page.recurring_kpi_last_paid"),
            snap.last_paid_text.clone(),
            theme.text_primary,
            theme,
        ))
}

fn kpi_card(
    label: String,
    value: String,
    value_color: gpui_kit::Hsla,
    theme: &SemanticTheme,
) -> impl IntoElement {
    div()
        .min_w_0()
        .p(px(14.0))
        .rounded(theme.radius_lg())
        .bg(theme.bg_surface)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .truncate()
                .text_size(px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_muted)
                .child(label),
        )
        .child(
            div()
                .truncate()
                .text_base()
                .font_weight(FontWeight::BOLD)
                .text_color(value_color)
                .child(value),
        )
}

fn render_history_card(
    snap: &RecurringDetailSnapshot,
    mobile: bool,
    loc: Locale,
    theme: &SemanticTheme,
) -> impl IntoElement {
    let pad = if mobile { 16.0 } else { 20.0 };

    let mut card = div()
        .id("recurring-detail-history-card")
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
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_primary)
                        .child(t(loc, "money_page.recurring_history_title")),
                )
                .child(
                    Badge::new(snap.payments_count_text.clone())
                        .secondary()
                        .theme(theme),
                ),
        );

    if snap.payments.is_empty() {
        card = card.child(
            Empty::new()
                .bordered(false)
                .py(px(16.0))
                .theme(theme)
                .child(
                    EmptyHeader::new()
                        .child(EmptyMedia::from_icon(AppIcon::Calendar).theme(theme))
                        .child(
                            EmptyDescription::new(t(loc, "money_page.recurring_history_empty"))
                                .theme(theme),
                        ),
                ),
        );
    } else {
        let mut list = div().w_full().flex().flex_col();
        for (idx, item) in snap.payments.iter().enumerate() {
            if idx > 0 {
                list = list.child(
                    div()
                        .w_full()
                        .h(px(1.0))
                        .bg(theme.border_subtle.opacity(0.65)),
                );
            }
            list = list.child(render_payment_history_row(item, theme));
        }
        card = card.child(list);
    }

    card
}

fn render_payment_history_row(
    item: &RecurringPaymentItem,
    theme: &SemanticTheme,
) -> impl IntoElement {
    let amount_color = match item.tx_type {
        TransactionType::Income => theme.income_color,
        TransactionType::Expense => theme.expense_color,
        TransactionType::Handover => theme.warning_color,
    };
    let timing_color = match item.timing {
        RecurringPaymentTiming::Early { .. } => theme.income_color,
        RecurringPaymentTiming::OnTime => theme.primary_hover,
        RecurringPaymentTiming::Late { .. } => theme.expense_color,
    };

    let mut sub_parts = vec![item.wallet_label.clone()];
    if let Some(ref recip) = item.recipient_summary {
        sub_parts.push(format!("→ {recip}"));
    }

    div()
        .id(format!("recurring-payment-row-{}", item.id))
        .w_full()
        .py(px(10.0))
        .flex()
        .flex_col()
        .gap(px(5.0))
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
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .child(item.scheduled_vs_paid_text.clone()),
                        )
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(theme.radius_sm())
                                .bg(timing_color.opacity(0.15))
                                .border_1()
                                .border_color(timing_color.opacity(0.38))
                                .text_size(px(10.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(timing_color)
                                .child(item.timing_label.clone()),
                        ),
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
                .truncate()
                .text_size(px(11.0))
                .text_color(theme.text_muted)
                .child(sub_parts.join(" · ")),
        )
        .children(item.note.as_ref().map(|note| {
            div()
                .w_full()
                .text_size(px(11.0))
                .text_color(theme.text_secondary)
                .child(note.clone())
        }))
}
