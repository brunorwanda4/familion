//! Day and Week tab views for the 5-tab Financial Report screen.

use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, IntoElement, ParentElement, Styled, div, px};
use rust_decimal::Decimal;
use umuryango_core_domain::models::{CategoryKind, TransactionType};
use umuryango_i18n::{t, t_args};

use crate::RootView;
use crate::common::{
    Badge, BadgeVariant, Card, CardAction, CardContent, CardDescription, CardHeader, CardSize,
    CardTitle, Empty, EmptyDescription, EmptyHeader, EmptyMedia, Item, ItemActions, ItemContent,
    ItemSize, Progress, Table, TableBody, TableCell, TableHead, TableHeader, TableRow,
};
use crate::components::icon::AppIcon;
use crate::screens::dashboard::formatters::format_rwf;
use crate::theme::SemanticTheme;

use super::charts::{render_cashflow_bars_card, render_category_breakdown_card};
use super::sections_shared::{
    kpi_box, render_core_kpis_grid, render_events_and_tasks_list, render_handover_audit_box,
    render_velocity_strip,
};
use super::types::ReportSnapshot;

pub fn render_day_tab(
    snap: &ReportSnapshot,
    is_mobile: bool,
    theme: &SemanticTheme,
) -> impl IntoElement + use<> {
    let loc = snap.locale;
    let eq = t_args(
        loc,
        "report.reconciliation_equation",
        &[
            ("opening", &format_rwf(snap.metrics.opening_balance)),
            ("income", &format_rwf(snap.metrics.external_income)),
            ("expense", &format_rwf(snap.metrics.expenses)),
            ("closing", &format_rwf(snap.metrics.closing_balance)),
        ],
    );

    let (pace_label, pace_col) = match snap.day.pace_delta_pct {
        Some(pct) if pct > 3.0 => (
            t_args(
                loc,
                "report.pace_above_avg",
                &[("pct", &format!("{pct:.0}"))],
            ),
            theme.expense_color,
        ),
        Some(pct) if pct < -3.0 => (
            t_args(
                loc,
                "report.pace_below_avg",
                &[("pct", &format!("{:.0}", pct.abs()))],
            ),
            theme.income_color,
        ),
        _ => (t(loc, "report.pace_on_avg"), theme.text_secondary),
    };

    let daily_txs: Vec<_> = snap
        .day
        .transactions
        .iter()
        .filter(|tx| tx.tx_type != TransactionType::Handover)
        .collect();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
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
                        .child(
                            CardTitle::new(t(loc, "report.daily_snapshot_title"))
                                .text_sm()
                                .theme(theme),
                        )
                        .child(CardDescription::new(eq).text_xs().theme(theme)),
                ),
        )
        .child(render_core_kpis_grid(snap, is_mobile, theme))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(if is_mobile { 12.0 } else { 16.0 }))
                .child(
                    Card::new()
                        .size(CardSize::Sm)
                        .flex_1()
                        .min_w(px(280.0))
                        .border_1()
                        .border_color(theme.border_subtle)
                        .theme(theme)
                        .child(
                            CardHeader::new()
                                .size(CardSize::Sm)
                                .action(
                                    CardAction::new().child(
                                        Badge::new(pace_label)
                                            .variant(BadgeVariant::Outline)
                                            .text_color(pace_col)
                                            .border_color(pace_col)
                                            .theme(theme),
                                    ),
                                )
                                .theme(theme)
                                .child(
                                    CardTitle::new(t(loc, "report.spending_pace_title"))
                                        .text_sm()
                                        .theme(theme),
                                ),
                        )
                        .child(
                            CardContent::new()
                                .size(CardSize::Sm)
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_lg()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.expense_color)
                                        .child(format_rwf(snap.day.spending_today)),
                                )
                                .child(div().text_xs().text_color(theme.text_muted).child(t_args(
                                    loc,
                                    "report.daily_avg_label",
                                    &[("amount", &format_rwf(snap.day.baseline_daily_avg))],
                                ))),
                        ),
                )
                .child(
                    Card::new()
                        .size(CardSize::Sm)
                        .flex_1()
                        .min_w(px(280.0))
                        .border_1()
                        .border_color(theme.border_subtle)
                        .theme(theme)
                        .child(
                            CardHeader::new().size(CardSize::Sm).theme(theme).child(
                                CardTitle::new(t(loc, "report.wallets_touched_title"))
                                    .text_sm()
                                    .theme(theme),
                            ),
                        )
                        .child(CardContent::new().size(CardSize::Sm).child(
                            if snap.day.wallets_touched.is_empty() {
                                div()
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .child(t(loc, "report.no_wallets_touched"))
                                    .into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .children(snap.day.wallets_touched.iter().map(|w| {
                                        Item::new()
                                            .size(ItemSize::Xs)
                                            .bg(theme.bg_canvas)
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
                                    }))
                                    .into_any_element()
                            },
                        )),
                ),
        )
        .child(
            Card::new()
                .size(CardSize::Sm)
                .w_full()
                .border_1()
                .border_color(theme.border_subtle)
                .theme(theme)
                .child(
                    CardHeader::new().size(CardSize::Sm).theme(theme).child(
                        CardTitle::new(t(loc, "report.day_transactions_title"))
                            .text_sm()
                            .theme(theme),
                    ),
                )
                .child(
                    CardContent::new()
                        .size(CardSize::Sm)
                        .child(if daily_txs.is_empty() {
                            Empty::new()
                                .p(px(20.0))
                                .theme(theme)
                                .child(
                                    EmptyHeader::new()
                                        .child(
                                            EmptyMedia::from_icon(AppIcon::Transactions)
                                                .theme(theme),
                                        )
                                        .child(
                                            EmptyDescription::new(t(loc, "report.no_day_activity"))
                                                .theme(theme),
                                        ),
                                )
                                .into_any_element()
                        } else {
                            Table::new("report-day-tx-table")
                                .theme(theme)
                                .child(
                                    TableHeader::new().theme(theme).child(
                                        TableRow::new()
                                            .theme(theme)
                                            .child(
                                                TableHead::new()
                                                    .label(t(loc, "report.col_date"))
                                                    .theme(theme),
                                            )
                                            .child(
                                                TableHead::new()
                                                    .label(t(loc, "report.col_category"))
                                                    .theme(theme),
                                            )
                                            .child(
                                                TableHead::new()
                                                    .label(t(loc, "report.col_description"))
                                                    .theme(theme),
                                            )
                                            .child(
                                                TableHead::new()
                                                    .label(t(loc, "report.col_wallet"))
                                                    .theme(theme),
                                            )
                                            .child(
                                                TableHead::new()
                                                    .label(t(loc, "report.col_amount"))
                                                    .align_right()
                                                    .theme(theme),
                                            ),
                                    ),
                                )
                                .child(TableBody::new().children(daily_txs.iter().enumerate().map(
                                    |(i, tx)| {
                                        let sign = if tx.tx_type == TransactionType::Income {
                                            "+"
                                        } else {
                                            "-"
                                        };
                                        TableRow::new()
                                            .last(i + 1 == daily_txs.len())
                                            .theme(theme)
                                            .child(
                                                TableCell::new()
                                                    .text(tx.time_label.clone())
                                                    .theme(theme),
                                            )
                                            .child(
                                                TableCell::new()
                                                    .text(tx.category.clone())
                                                    .theme(theme),
                                            )
                                            .child(
                                                TableCell::new()
                                                    .text(tx.description.clone())
                                                    .theme(theme),
                                            )
                                            .child(
                                                TableCell::new()
                                                    .text(tx.wallet_name.clone())
                                                    .theme(theme),
                                            )
                                            .child(
                                                TableCell::new()
                                                    .text(format!(
                                                        "{sign}{}",
                                                        format_rwf(tx.amount)
                                                    ))
                                                    .align_right()
                                                    .theme(theme),
                                            )
                                    },
                                )))
                                .into_any_element()
                        }),
                ),
        )
        .when(snap.is_family || !snap.day.handovers.is_empty(), |d| {
            d.child(render_handover_audit_box(snap, &snap.day.handovers, theme))
        })
        .child(
            Card::new()
                .size(CardSize::Sm)
                .w_full()
                .border_1()
                .border_color(theme.border_subtle)
                .theme(theme)
                .child(
                    CardHeader::new().size(CardSize::Sm).theme(theme).child(
                        CardTitle::new(t(loc, "report.day_events_tasks_title"))
                            .text_sm()
                            .theme(theme),
                    ),
                )
                .child(CardContent::new().size(CardSize::Sm).child(
                    if snap.day.events.is_empty() && snap.day.tasks.is_empty() {
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(t(loc, "report.no_tasks_recorded"))
                            .into_any_element()
                    } else {
                        render_events_and_tasks_list(&snap.day.events, &snap.day.tasks, loc, theme)
                            .into_any_element()
                    },
                )),
        )
}

pub fn render_week_tab(
    snap: &ReportSnapshot,
    is_mobile: bool,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = snap.locale;
    let task_pct = (snap.week.tasks_done * 100)
        .checked_div(snap.week.tasks_total)
        .unwrap_or(0) as f32;

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(render_core_kpis_grid(snap, is_mobile, theme))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(if is_mobile { 12.0 } else { 16.0 }))
                .child(kpi_box(
                    t(loc, "report.avg_spend_per_day"),
                    format_rwf(snap.week.avg_spend_per_day),
                    snap.window.range_label.clone(),
                    theme.expense_color,
                    theme,
                ))
                .child(kpi_box(
                    t(loc, "report.weekly_task_score"),
                    format!("{}/{}", snap.week.tasks_done, snap.week.tasks_total),
                    t_args(
                        loc,
                        "report.tasks_completed_ratio",
                        &[
                            ("done", &snap.week.tasks_done.to_string()),
                            ("total", &snap.week.tasks_total.to_string()),
                        ],
                    ),
                    theme.income_color,
                    theme,
                )),
        )
        .child(render_velocity_strip(snap, is_mobile, theme))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(if is_mobile { 12.0 } else { 16.0 }))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(300.0))
                        .child(render_cashflow_bars_card(
                            "report-week-cashflow",
                            t(loc, "report.mon_sun_cashflow_title"),
                            snap.window.range_label.clone(),
                            &snap.week.y_ticks,
                            &snap.week.mon_sun_bars,
                            loc,
                            is_mobile,
                            theme,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(300.0))
                        .child(render_category_breakdown_card(
                            "report-week-cats",
                            t(loc, "report.top_spending_categories"),
                            CategoryKind::Expense,
                            &snap.week.top_categories,
                            false,
                            loc,
                            is_mobile,
                            theme,
                            cx,
                        )),
                ),
        )
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(if is_mobile { 12.0 } else { 16.0 }))
                .child(
                    Card::new()
                        .size(CardSize::Sm)
                        .flex_1()
                        .min_w(px(280.0))
                        .border_1()
                        .border_color(theme.border_subtle)
                        .theme(theme)
                        .child(
                            CardHeader::new().size(CardSize::Sm).theme(theme).child(
                                CardTitle::new(t(loc, "report.recurring_paid_due_title"))
                                    .text_sm()
                                    .theme(theme),
                            ),
                        )
                        .child(CardContent::new().size(CardSize::Sm).child(
                            if snap.week.recurring_bills.is_empty() {
                                div()
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .child(t(loc, "report.no_recurring_recorded"))
                                    .into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .children(snap.week.recurring_bills.iter().take(6).map(|r| {
                                        let badge = if r.paid_in_window {
                                            t(loc, "report.recurring_paid_badge")
                                        } else {
                                            t(loc, "report.recurring_due_next_7d")
                                        };
                                        Item::new()
                                            .size(ItemSize::Xs)
                                            .bg(theme.bg_canvas)
                                            .justify_between()
                                            .theme(theme)
                                            .child(
                                                ItemContent::new().child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(theme.text_primary)
                                                        .child(format!(
                                                            "{} ({})",
                                                            r.title, r.next_due_date
                                                        )),
                                                ),
                                            )
                                            .child(
                                                ItemActions::new()
                                                    .child(
                                                        Badge::new(badge)
                                                            .variant(BadgeVariant::Outline)
                                                            .theme(theme),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(theme.text_primary)
                                                            .child(format_rwf(r.amount)),
                                                    ),
                                            )
                                    }))
                                    .into_any_element()
                            },
                        )),
                )
                .child(
                    Card::new()
                        .size(CardSize::Sm)
                        .flex_1()
                        .min_w(px(280.0))
                        .border_1()
                        .border_color(theme.border_subtle)
                        .theme(theme)
                        .child(
                            CardHeader::new().size(CardSize::Sm).theme(theme).child(
                                CardTitle::new(t(loc, "report.weekly_project_allocs"))
                                    .text_sm()
                                    .theme(theme),
                            ),
                        )
                        .child(CardContent::new().size(CardSize::Sm).child(
                            if snap.week.project_allocs.is_empty() {
                                div()
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .child(t(loc, "report.no_projects_recorded"))
                                    .into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(10.0))
                                    .children(snap.week.project_allocs.iter().take(5).map(|p| {
                                        div()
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
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme.text_primary)
                                                            .child(p.name.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(theme.text_muted)
                                                            .child(format!(
                                                                "{} / {} ({}%)",
                                                                format_rwf(p.allocated_amount),
                                                                format_rwf(p.target_amount),
                                                                p.pct
                                                            )),
                                                    ),
                                            )
                                            .child(
                                                Progress::new(p.pct.clamp(0, 100) as f32)
                                                    .indicator_color(theme.income_color)
                                                    .theme(theme),
                                            )
                                    }))
                                    .into_any_element()
                            },
                        )),
                ),
        )
        .when(
            snap.is_family || snap.metrics.handover_audit_total > Decimal::ZERO,
            |d| {
                d.child(render_handover_audit_box(
                    snap,
                    &snap.period_handovers,
                    theme,
                ))
            },
        )
        .child(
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
                                    "report.tasks_completed_ratio",
                                    &[
                                        ("done", &snap.week.tasks_done.to_string()),
                                        ("total", &snap.week.tasks_total.to_string()),
                                    ],
                                ))
                                .variant(BadgeVariant::Outline)
                                .theme(theme),
                            ),
                        )
                        .theme(theme)
                        .child(
                            CardTitle::new(t(loc, "report.weekly_task_score"))
                                .text_sm()
                                .theme(theme),
                        ),
                )
                .child(
                    CardContent::new()
                        .size(CardSize::Sm)
                        .gap(px(12.0))
                        .child(
                            Progress::new(task_pct)
                                .indicator_color(theme.income_color)
                                .theme(theme),
                        )
                        .child(
                            if snap.week.events.is_empty() && snap.week.tasks.is_empty() {
                                div()
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .child(t(loc, "report.no_tasks_recorded"))
                                    .into_any_element()
                            } else {
                                render_events_and_tasks_list(
                                    &snap.week.events,
                                    &snap.week.tasks,
                                    loc,
                                    theme,
                                )
                                .into_any_element()
                            },
                        ),
                ),
        )
}
