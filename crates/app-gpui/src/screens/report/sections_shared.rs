//! Shared report section blocks: isolation banner, core KPIs, money velocity, wallets/custody,
//! handover audit box, commitments, events/tasks, and Mother's Report share dialog.

use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, Hsla, IntoElement, ParentElement, Styled, div, px};
use umuryango_core_domain::models::{LoanDirection, LoanStatus};
use umuryango_core_domain::reporting::{LocalizedExporter, generate_mothers_report};
use umuryango_i18n::{Locale, t, t_args};

use crate::RootView;
use crate::common::{
    Badge, BadgeVariant, Button, ButtonSize, Card, CardAction, CardContent, CardDescription,
    CardHeader, CardSize, CardTitle, DialogContent, DialogDescription, DialogFooter, DialogHeader,
    DialogOverlay, DialogPortal, DialogTitle, Empty, EmptyDescription, EmptyHeader, EmptyMedia,
    Item, ItemActions, ItemContent, ItemMedia, ItemSize, Progress, ProgressLabel, ProgressValue,
    Separator, Table, TableBody, TableCell, TableHead, TableHeader, TableRow,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::screens::dashboard::formatters::format_rwf;
use crate::state::AppState;
use crate::theme::SemanticTheme;

use super::types::{
    EventSummaryRow, HandoverAuditRow, LoanSummaryRow, RecurringSummaryRow, ReportSnapshot,
    TaskSummaryRow,
};

pub fn render_scope_banner(
    snap: &ReportSnapshot,
    theme: &SemanticTheme,
) -> impl IntoElement + use<> {
    let loc = snap.locale;
    let (icon, notice, accent) = if snap.is_family {
        (
            AppIcon::FamilyLedger,
            t(loc, "report.family_audit_notice"),
            theme.warning_color,
        )
    } else {
        (
            AppIcon::PersonalWallet,
            t(loc, "report.personal_isolation_notice"),
            theme.primary,
        )
    };

    div()
        .w_full()
        .px(px(14.0))
        .py(px(10.0))
        .bg(theme.bg_surface)
        .border_1()
        .border_color(theme.border_subtle)
        .border_l_4()
        .border_color(accent)
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .min_w_0()
                .flex_1()
                .child(app_icon(icon, IconSize::Sm, IconTone::AccentPrimary, theme))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_secondary)
                        .child(notice),
                ),
        )
        .child(
            Badge::new(snap.scope_title.clone())
                .variant(BadgeVariant::Secondary)
                .theme(theme),
        )
}

pub fn render_core_kpis_grid(
    snap: &ReportSnapshot,
    is_mobile: bool,
    theme: &SemanticTheme,
) -> impl IntoElement + use<> {
    let loc = snap.locale;
    let net_col = if snap.metrics.net_cash_flow.is_sign_negative() {
        theme.expense_color
    } else {
        theme.income_color
    };

    let cards = vec![
        kpi_box(
            t(loc, "report.opening_balance"),
            format_rwf(snap.metrics.opening_balance),
            snap.window.range_label.clone(),
            theme.text_primary,
            theme,
        ),
        kpi_box(
            t(loc, "report.external_income"),
            format_rwf(snap.metrics.external_income),
            t_args(
                loc,
                "report.transactions_count",
                &[("count", &snap.metrics.income_tx_count.to_string())],
            ),
            theme.income_color,
            theme,
        ),
        kpi_box(
            t(loc, "report.expenses"),
            format_rwf(snap.metrics.expenses),
            t_args(
                loc,
                "report.transactions_count",
                &[("count", &snap.metrics.expense_tx_count.to_string())],
            ),
            theme.expense_color,
            theme,
        ),
        kpi_box(
            t(loc, "report.net_cash_flow"),
            format_rwf(snap.metrics.net_cash_flow),
            format!(
                "{}: {:.1}%",
                t(loc, "report.savings_rate"),
                snap.metrics.savings_rate_pct
            ),
            net_col,
            theme,
        ),
        kpi_box(
            t(loc, "report.closing_balance"),
            format_rwf(snap.metrics.closing_balance),
            snap.window.title.clone(),
            theme.text_primary,
            theme,
        ),
    ];

    div()
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(if is_mobile { 10.0 } else { 14.0 }))
        .children(cards)
}

pub fn kpi_box(
    label: String,
    value: String,
    sub: String,
    color: Hsla,
    theme: &SemanticTheme,
) -> impl IntoElement + use<> {
    Card::new()
        .size(CardSize::Sm)
        .flex_1()
        .min_w(px(165.0))
        .border_1()
        .border_color(theme.border_subtle)
        .theme(theme)
        .child(
            CardHeader::new()
                .size(CardSize::Sm)
                .theme(theme)
                .child(div().text_xs().text_color(theme.text_muted).child(label)),
        )
        .child(
            CardContent::new()
                .size(CardSize::Sm)
                .gap(px(4.0))
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::BOLD)
                        .text_color(color)
                        .child(value),
                )
                .child(div().text_xs().text_color(theme.text_muted).child(sub)),
        )
}

pub fn render_velocity_strip(
    snap: &ReportSnapshot,
    is_mobile: bool,
    theme: &SemanticTheme,
) -> impl IntoElement + use<> {
    let loc = snap.locale;
    let inc = &snap.metrics.income_velocity;
    let exp = &snap.metrics.expense_velocity;
    let cols = [
        (t(loc, "report.velocity_per_day"), inc.per_day, exp.per_day),
        (
            t(loc, "report.velocity_per_week"),
            inc.per_week,
            exp.per_week,
        ),
        (
            t(loc, "report.velocity_per_month"),
            inc.per_month,
            exp.per_month,
        ),
        (
            t(loc, "report.velocity_per_year"),
            inc.per_year,
            exp.per_year,
        ),
    ];

    Card::new()
        .size(CardSize::Sm)
        .w_full()
        .border_1()
        .border_color(theme.border_subtle)
        .theme(theme)
        .child(
            CardHeader::new()
                .size(CardSize::Sm)
                .action(
                    CardAction::new().child(
                        Badge::new(t_args(
                            loc,
                            "report.savings_rate_value",
                            &[("pct", &format!("{:.1}", snap.metrics.savings_rate_pct))],
                        ))
                        .variant(BadgeVariant::Outline)
                        .theme(theme),
                    ),
                )
                .theme(theme)
                .child(
                    CardTitle::new(t(loc, "report.money_velocity_title"))
                        .text_sm()
                        .theme(theme),
                )
                .child(
                    CardDescription::new(format!(
                        "{} · {}",
                        t(loc, "report.velocity_income_sub"),
                        t(loc, "report.velocity_expense_sub")
                    ))
                    .text_xs()
                    .theme(theme),
                ),
        )
        .child(
            CardContent::new().size(CardSize::Sm).child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(if is_mobile { 10.0 } else { 14.0 }))
                    .children(cols.into_iter().map(|(label, in_v, out_v)| {
                        div()
                            .flex_1()
                            .min_w(px(150.0))
                            .p(px(12.0))
                            .bg(theme.bg_canvas)
                            .border_1()
                            .border_color(theme.border_subtle)
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(div().text_xs().text_color(theme.text_muted).child(label))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.income_color)
                                    .child(format!("+{}", format_rwf(in_v))),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.expense_color)
                                    .child(format!("-{}", format_rwf(out_v))),
                            )
                    })),
            ),
        )
}

pub fn render_wallets_custody_card(
    snap: &ReportSnapshot,
    is_mobile: bool,
    theme: &SemanticTheme,
) -> impl IntoElement + use<> {
    let loc = snap.locale;
    let title = if snap.is_family {
        t(loc, "report.custody_who_holds_what")
    } else {
        t(loc, "report.personal_wallets_breakdown")
    };

    Card::new()
        .size(CardSize::Sm)
        .w_full()
        .border_1()
        .border_color(theme.border_subtle)
        .theme(theme)
        .child(
            CardHeader::new()
                .size(CardSize::Sm)
                .theme(theme)
                .child(CardTitle::new(title).text_sm().theme(theme)),
        )
        .child(
            CardContent::new()
                .size(CardSize::Sm)
                .child(if snap.wallets.is_empty() {
                    Empty::new()
                        .p(px(20.0))
                        .theme(theme)
                        .child(
                            EmptyHeader::new()
                                .child(EmptyMedia::from_icon(AppIcon::PersonalWallet).theme(theme))
                                .child(
                                    EmptyDescription::new(t(loc, "report.no_wallets_in_report"))
                                        .theme(theme),
                                ),
                        )
                        .into_any_element()
                } else if snap.is_family {
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .children(snap.custody_groups.iter().map(|group| {
                            div()
                                .w_full()
                                .p(px(12.0))
                                .bg(theme.bg_canvas)
                                .border_1()
                                .border_color(theme.border_subtle)
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(
                                    Progress::new(group.share_pct as f32)
                                        .indicator_color(theme.income_color)
                                        .theme(theme)
                                        .child(
                                            ProgressLabel::new(group.custodian_name.clone())
                                                .theme(theme),
                                        )
                                        .child(
                                            ProgressValue::new(format!(
                                                "{} ({}%)",
                                                format_rwf(group.total_balance),
                                                group.share_pct
                                            ))
                                            .theme(theme),
                                        ),
                                )
                                .child(div().flex().flex_col().gap(px(6.0)).children(
                                    group.wallets.iter().map(|w| {
                                        Item::new()
                                            .size(ItemSize::Xs)
                                            .justify_between()
                                            .theme(theme)
                                            .child(
                                                ItemContent::new().child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(theme.text_primary)
                                                        .child(format!(
                                                            "{} ({})",
                                                            w.name, w.channel_label
                                                        )),
                                                ),
                                            )
                                            .child(
                                                ItemActions::new().child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(theme.text_primary)
                                                        .child(format_rwf(w.balance)),
                                                ),
                                            )
                                    }),
                                ))
                        }))
                        .into_any_element()
                } else {
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(if is_mobile { 10.0 } else { 12.0 }))
                        .children(snap.wallets.iter().map(|w| {
                            div()
                                .flex_1()
                                .min_w(px(210.0))
                                .p(px(12.0))
                                .bg(theme.bg_canvas)
                                .border_1()
                                .border_color(theme.border_subtle)
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.text_primary)
                                                .child(w.name.clone()),
                                        )
                                        .child(
                                            Badge::new(w.channel_label.clone())
                                                .variant(BadgeVariant::Outline)
                                                .theme(theme),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.income_color)
                                        .child(format_rwf(w.balance)),
                                )
                                .child(div().text_xs().text_color(theme.text_muted).child(format!(
                                    "+{} / -{}",
                                    format_rwf(w.period_in),
                                    format_rwf(w.period_out)
                                )))
                        }))
                        .into_any_element()
                }),
        )
}

pub fn render_handover_audit_box(
    snap: &ReportSnapshot,
    handovers: &[HandoverAuditRow],
    theme: &SemanticTheme,
) -> impl IntoElement + use<> {
    let loc = snap.locale;
    Card::new()
        .size(CardSize::Sm)
        .w_full()
        .bg(theme.warning_color.opacity(0.08))
        .border_1()
        .border_color(theme.warning_color)
        .theme(theme)
        .child(
            CardHeader::new()
                .size(CardSize::Sm)
                .action(
                    CardAction::new().child(
                        Badge::new(format_rwf(snap.metrics.handover_audit_total))
                            .variant(BadgeVariant::Outline)
                            .text_color(theme.warning_color)
                            .border_color(theme.warning_color)
                            .theme(theme),
                    ),
                )
                .theme(theme)
                .child(
                    CardTitle::new(t(loc, "report.handover_audit_title"))
                        .text_sm()
                        .theme(theme),
                )
                .child(
                    CardDescription::new(t(loc, "report.handover_audit_desc"))
                        .text_xs()
                        .theme(theme),
                ),
        )
        .child(
            CardContent::new()
                .size(CardSize::Sm)
                .child(if handovers.is_empty() {
                    div()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child(t(loc, "report.no_handovers_recorded"))
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .children(handovers.iter().take(6).map(|h| {
                            Item::new()
                                .size(ItemSize::Xs)
                                .bg(theme.bg_surface)
                                .justify_between()
                                .theme(theme)
                                .child(ItemMedia::new().theme(theme).child(app_icon(
                                    AppIcon::Handover,
                                    IconSize::Xs,
                                    IconTone::Muted,
                                    theme,
                                )))
                                .child(
                                    ItemContent::new().child(
                                        div().text_xs().text_color(theme.text_primary).child(
                                            format!(
                                                "{} · {} -> {} ({})",
                                                h.date_label,
                                                h.from_wallet,
                                                h.to_wallet,
                                                h.actor_name
                                            ),
                                        ),
                                    ),
                                )
                                .child(
                                    ItemActions::new().child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.warning_color)
                                            .child(format_rwf(h.amount)),
                                    ),
                                )
                        }))
                        .into_any_element()
                }),
        )
}

pub fn render_commitments_pair(
    recurring: &[RecurringSummaryRow],
    loans: &[LoanSummaryRow],
    locale: Locale,
    is_mobile: bool,
    theme: &SemanticTheme,
) -> impl IntoElement + use<> {
    let rec_card = Card::new()
        .size(CardSize::Sm)
        .flex_1()
        .min_w(px(280.0))
        .border_1()
        .border_color(theme.border_subtle)
        .theme(theme)
        .child(
            CardHeader::new().size(CardSize::Sm).theme(theme).child(
                CardTitle::new(t(locale, "report.recurring_bills_title"))
                    .text_sm()
                    .theme(theme),
            ),
        )
        .child(
            CardContent::new()
                .size(CardSize::Sm)
                .child(if recurring.is_empty() {
                    div()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child(t(locale, "report.no_recurring_recorded"))
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .children(recurring.iter().take(6).map(|r| {
                            let badge = if r.paid_in_window {
                                t(locale, "report.recurring_paid_badge")
                            } else if r.due_in_next_7d {
                                t(locale, "report.recurring_due_next_7d")
                            } else if r.is_active {
                                t(locale, "report.status_active")
                            } else {
                                t(locale, "report.status_paused")
                            };
                            Item::new()
                                .size(ItemSize::Xs)
                                .bg(theme.bg_canvas)
                                .justify_between()
                                .theme(theme)
                                .child(
                                    ItemContent::new().child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.text_primary)
                                                    .child(r.title.clone()),
                                            )
                                            .child(
                                                div().text_xs().text_color(theme.text_muted).child(
                                                    format!("{} · {}", r.next_due_date, badge),
                                                ),
                                            ),
                                    ),
                                )
                                .child(
                                    ItemActions::new().child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.text_primary)
                                            .child(format_rwf(r.amount)),
                                    ),
                                )
                        }))
                        .into_any_element()
                }),
        );

    let loans_card = Card::new()
        .size(CardSize::Sm)
        .flex_1()
        .min_w(px(280.0))
        .border_1()
        .border_color(theme.border_subtle)
        .theme(theme)
        .child(
            CardHeader::new().size(CardSize::Sm).theme(theme).child(
                CardTitle::new(t(locale, "report.loans_debts_title"))
                    .text_sm()
                    .theme(theme),
            ),
        )
        .child(
            CardContent::new()
                .size(CardSize::Sm)
                .child(if loans.is_empty() {
                    div()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child(t(locale, "report.no_loans_recorded"))
                        .into_any_element()
                } else {
                    Table::new("report-loans-table")
                        .theme(theme)
                        .child(
                            TableHeader::new().theme(theme).child(
                                TableRow::new()
                                    .theme(theme)
                                    .child(
                                        TableHead::new()
                                            .label(t(locale, "report.col_description"))
                                            .theme(theme),
                                    )
                                    .child(
                                        TableHead::new()
                                            .label(t(locale, "report.col_remaining"))
                                            .align_right()
                                            .theme(theme),
                                    ),
                            ),
                        )
                        .child(
                            TableBody::new().children(loans.iter().take(6).enumerate().map(
                                |(i, l)| {
                                    let dir = match l.direction {
                                        LoanDirection::Lent => t(locale, "report.direction_lent"),
                                        LoanDirection::Borrowed => {
                                            t(locale, "report.direction_borrowed")
                                        }
                                    };
                                    let st = match l.status {
                                        LoanStatus::Repaid => t(locale, "report.status_repaid"),
                                        LoanStatus::Defaulted => {
                                            t(locale, "report.status_defaulted")
                                        }
                                        LoanStatus::Active => t(locale, "report.status_active"),
                                    };
                                    TableRow::new()
                                        .last(i + 1 == loans.len().min(6))
                                        .theme(theme)
                                        .child(
                                            TableCell::new()
                                                .text(format!("{} ({dir} · {st})", l.counterparty))
                                                .theme(theme),
                                        )
                                        .child(
                                            TableCell::new()
                                                .text(format_rwf(l.remaining))
                                                .align_right()
                                                .theme(theme),
                                        )
                                },
                            )),
                        )
                        .into_any_element()
                }),
        );

    div()
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(if is_mobile { 12.0 } else { 16.0 }))
        .child(rec_card)
        .child(loans_card)
}

pub fn render_events_and_tasks_list(
    events: &[EventSummaryRow],
    tasks: &[TaskSummaryRow],
    locale: Locale,
    theme: &SemanticTheme,
) -> impl IntoElement + use<> {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .children(events.iter().take(6).map(|e| {
            Item::new()
                .size(ItemSize::Xs)
                .bg(theme.bg_canvas)
                .justify_between()
                .theme(theme)
                .child(ItemMedia::new().theme(theme).child(app_icon(
                    AppIcon::Calendar,
                    IconSize::Xs,
                    IconTone::AccentPrimary,
                    theme,
                )))
                .child(
                    ItemContent::new().child(
                        div()
                            .text_xs()
                            .text_color(theme.text_primary)
                            .child(format!("{} · {}", e.date_label, e.title)),
                    ),
                )
                .child(
                    ItemActions::new().child(
                        Badge::new(if e.is_completed {
                            t(locale, "report.status_completed")
                        } else {
                            t(locale, "report.status_pending")
                        })
                        .variant(BadgeVariant::Outline)
                        .theme(theme),
                    ),
                )
        }))
        .children(tasks.iter().take(6).map(|tsk| {
            Item::new()
                .size(ItemSize::Xs)
                .bg(theme.bg_canvas)
                .justify_between()
                .theme(theme)
                .child(ItemMedia::new().theme(theme).child(app_icon(
                    if tsk.is_completed {
                        AppIcon::Check
                    } else {
                        AppIcon::FuturePlans
                    },
                    IconSize::Xs,
                    IconTone::Muted,
                    theme,
                )))
                .child(
                    ItemContent::new().child(
                        div()
                            .text_xs()
                            .text_color(theme.text_primary)
                            .child(format!("{} · {}", tsk.due_label, tsk.title)),
                    ),
                )
                .child(
                    ItemActions::new().child(
                        Badge::new(if tsk.is_completed {
                            t(locale, "report.status_completed")
                        } else {
                            t(locale, "report.status_pending")
                        })
                        .variant(if tsk.is_completed {
                            BadgeVariant::Secondary
                        } else {
                            BadgeVariant::Outline
                        })
                        .theme(theme),
                    ),
                )
        }))
}

pub fn render_mothers_report_dialog(
    state: &AppState,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = state.locale;
    let now = chrono::Utc::now();
    let start = now - chrono::Duration::days(30);
    let legacy = generate_mothers_report(
        state.active_scope,
        &state.wallets,
        &state.transactions,
        &state.projects,
        &state.loans,
        &state.future_plans,
        start,
        now,
    );
    let whatsapp_text = LocalizedExporter::format_mothers_report(&legacy, loc);
    let copy_text = whatsapp_text.clone();
    let copy_ok = t(loc, "report.share_copied");
    let view_for_close = cx.entity().clone();

    DialogPortal::new().priority(16).child(
        DialogOverlay::new("mothers-report-overlay")
            .on_click(cx.listener(|this, _, _, cx| {
                this.set_report_share_dialog_open(false, cx);
            }))
            .child(
                DialogContent::new("mothers-report-dialog")
                    .show_close_button(true)
                    .on_close(move |_window, cx| {
                        view_for_close.update(cx, |this, cx| {
                            this.set_report_share_dialog_open(false, cx);
                        });
                    })
                    .theme(theme)
                    .child(
                        DialogHeader::new()
                            .child(
                                DialogTitle::new(t(loc, "report.mothers_report_title"))
                                    .theme(theme),
                            )
                            .child(
                                DialogDescription::new(t(loc, "report.mothers_report_dialog_desc"))
                                    .theme(theme),
                            ),
                    )
                    .child(Separator::new().theme(theme))
                    .child(
                        div()
                            .id("mothers-report-preview-scroll")
                            .w_full()
                            .max_h(px(260.0))
                            .overflow_y_scroll()
                            .p(px(12.0))
                            .bg(theme.bg_canvas)
                            .border_1()
                            .border_color(theme.border_subtle)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.text_primary)
                                    .child(whatsapp_text),
                            ),
                    )
                    .child(
                        DialogFooter::new()
                            .show_close_button(true, t(loc, "report.close_btn"))
                            .on_close(cx.listener(|this, _, _, cx| {
                                this.set_report_share_dialog_open(false, cx);
                            }))
                            .theme(theme)
                            .child(
                                Button::new("mothers-dialog-link-btn")
                                    .outline()
                                    .size(ButtonSize::Sm)
                                    .icon_start(AppIcon::Language)
                                    .label(t(loc, "report.share_magic_link"))
                                    .theme(theme)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_create_magic_link(cx);
                                    })),
                            )
                            .child(
                                Button::new("mothers-dialog-copy-btn")
                                    .size(ButtonSize::Sm)
                                    .icon_start(AppIcon::Share)
                                    .label(t(loc, "report.copy_whatsapp"))
                                    .bg(theme.income_color)
                                    .theme(theme)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_to_clipboard(
                                            copy_text.clone(),
                                            copy_ok.clone(),
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            ),
    )
}
