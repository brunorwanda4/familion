//! All-Time Master Report tab view (`All`) including Net Worth, Identity/Member Directory,
//! Year-by-Year History, Complete Registers, and PDF full transaction appendix toggle.

use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, IntoElement, ParentElement, Styled, div, px};
use umuryango_core_domain::models::TransactionType;
use umuryango_i18n::{t, t_args};

use crate::RootView;
use crate::common::{
    Badge, BadgeVariant, Card, CardAction, CardContent, CardDescription, CardHeader, CardSize,
    CardTitle, Switch, Table, TableBody, TableCell, TableHead, TableHeader, TableRow,
};
use crate::screens::dashboard::formatters::format_rwf;
use crate::theme::SemanticTheme;

use super::sections_shared::{
    kpi_box, render_commitments_pair, render_core_kpis_grid, render_events_and_tasks_list,
    render_handover_audit_box, render_velocity_strip, render_wallets_custody_card,
};
use super::types::ReportSnapshot;

const MAX_UI_LEDGER_ROWS: usize = 100;

pub fn render_all_tab(
    snap: &ReportSnapshot,
    include_appendix: bool,
    is_mobile: bool,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = snap.locale;
    let net_col = if snap.all.true_net_worth.is_sign_negative() {
        theme.expense_color
    } else {
        theme.income_color
    };

    let identity_card = Card::new()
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
                        Badge::new(snap.scope_title.clone())
                            .variant(BadgeVariant::Outline)
                            .theme(theme),
                    ),
                )
                .theme(theme)
                .child(
                    CardTitle::new(t(loc, "report.identity_scope_header"))
                        .text_sm()
                        .theme(theme),
                ),
        )
        .child(
            CardContent::new()
                .size(CardSize::Sm)
                .gap(px(12.0))
                .when(snap.is_family, |c| {
                    c.child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(14.0))
                            .child(kpi_box(
                                t(loc, "report.family_name_label"),
                                snap.all
                                    .family_name
                                    .clone()
                                    .unwrap_or_else(|| snap.scope_title.clone()),
                                t(loc, "report.family_scope_title"),
                                theme.text_primary,
                                theme,
                            ))
                            .child(kpi_box(
                                t(loc, "report.family_invite_code_label"),
                                snap.all
                                    .invite_code
                                    .clone()
                                    .unwrap_or_else(|| "\u{2014}".to_string()),
                                t(loc, "report.member_directory_title"),
                                theme.primary,
                                theme,
                            )),
                    )
                })
                .when(snap.is_family && !snap.all.members.is_empty(), |c| {
                    c.child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text_muted)
                            .child(t(loc, "report.member_directory_title")),
                    )
                    .child(
                        Table::new("report-all-members-table")
                            .theme(theme)
                            .child(
                                TableHeader::new().theme(theme).child(
                                    TableRow::new()
                                        .theme(theme)
                                        .child(
                                            TableHead::new()
                                                .label(t(loc, "report.col_member"))
                                                .theme(theme),
                                        )
                                        .child(
                                            TableHead::new()
                                                .label(t(loc, "report.col_role"))
                                                .theme(theme),
                                        )
                                        .child(
                                            TableHead::new()
                                                .label(t(loc, "report.col_held"))
                                                .align_right()
                                                .theme(theme),
                                        ),
                                ),
                            )
                            .child(TableBody::new().children(
                                snap.all.members.iter().enumerate().map(|(i, m)| {
                                    let role_text = match &m.relationship_label {
                                        Some(rel) => format!("{} ({rel})", m.role_label),
                                        None => m.role_label.clone(),
                                    };
                                    TableRow::new()
                                        .last(i + 1 == snap.all.members.len())
                                        .theme(theme)
                                        .child(
                                            TableCell::new()
                                                .text(format!("{} · {}", m.name, m.phone))
                                                .theme(theme),
                                        )
                                        .child(TableCell::new().text(role_text).theme(theme))
                                        .child(
                                            TableCell::new()
                                                .text(format_rwf(m.held_balance))
                                                .align_right()
                                                .theme(theme),
                                        )
                                }),
                            )),
                    )
                })
                .when(!snap.is_family, |c| {
                    c.child(
                        div()
                            .text_xs()
                            .text_color(theme.text_secondary)
                            .child(t(loc, "report.personal_isolation_notice")),
                    )
                }),
        );

    let net_worth_card = Card::new()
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
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .text_color(net_col)
                            .child(format_rwf(snap.all.true_net_worth)),
                    ),
                )
                .theme(theme)
                .child(
                    CardTitle::new(t(loc, "report.true_net_worth_title"))
                        .text_sm()
                        .theme(theme),
                )
                .child(
                    CardDescription::new(t(loc, "report.net_worth_formula"))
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
                    .child(kpi_box(
                        t(loc, "report.liquid_wallets_label"),
                        format_rwf(snap.all.liquid_wallets),
                        snap.scope_title.clone(),
                        theme.income_color,
                        theme,
                    ))
                    .child(kpi_box(
                        t(loc, "report.allocated_projects_label"),
                        format_rwf(snap.all.allocated_projects),
                        t(loc, "report.active_projects"),
                        theme.income_color,
                        theme,
                    ))
                    .child(kpi_box(
                        t(loc, "report.owed_to_us_label"),
                        format_rwf(snap.all.owed_to_us),
                        t(loc, "report.direction_lent"),
                        theme.text_primary,
                        theme,
                    ))
                    .child(kpi_box(
                        t(loc, "report.we_owe_label"),
                        format_rwf(snap.all.we_owe),
                        t(loc, "report.direction_borrowed"),
                        theme.expense_color,
                        theme,
                    )),
            ),
        );

    let appendix_toggle_card = Card::new()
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
                        Switch::new("report-include-tx-appendix-switch")
                            .checked(include_appendix)
                            .theme(theme)
                            .on_change(cx.listener(|this, checked, _, cx| {
                                this.set_report_include_tx_appendix(*checked, cx);
                            })),
                    ),
                )
                .theme(theme)
                .child(
                    CardTitle::new(t(loc, "report.include_full_tx_list"))
                        .text_sm()
                        .theme(theme),
                )
                .child(
                    CardDescription::new(t(loc, "report.full_tx_list_hint"))
                        .text_xs()
                        .theme(theme),
                ),
        );

    let total_rows = snap.all.full_ledger.len();
    let shown_rows = total_rows.min(MAX_UI_LEDGER_ROWS);

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(identity_card)
        .child(net_worth_card)
        .child(
            Card::new()
                .size(CardSize::Sm)
                .w_full()
                .border_1()
                .border_color(theme.border_subtle)
                .theme(theme)
                .child(
                    CardHeader::new().size(CardSize::Sm).theme(theme).child(
                        CardTitle::new(t(loc, "report.lifetime_statement_title"))
                            .text_sm()
                            .theme(theme),
                    ),
                ),
        )
        .child(render_core_kpis_grid(snap, is_mobile, theme))
        .child(render_velocity_strip(snap, is_mobile, theme))
        .child(render_wallets_custody_card(snap, is_mobile, theme))
        .child(
            Card::new()
                .size(CardSize::Sm)
                .w_full()
                .border_1()
                .border_color(theme.border_subtle)
                .theme(theme)
                .child(
                    CardHeader::new().size(CardSize::Sm).theme(theme).child(
                        CardTitle::new(t(loc, "report.year_by_year_history"))
                            .text_sm()
                            .theme(theme),
                    ),
                )
                .child(CardContent::new().size(CardSize::Sm).child(
                    if snap.all.yearly_history.is_empty() {
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(t(loc, "report.no_data_in_period"))
                            .into_any_element()
                    } else {
                        Table::new("report-all-years-table")
                            .theme(theme)
                            .child(
                                TableHeader::new().theme(theme).child(
                                    TableRow::new()
                                        .theme(theme)
                                        .child(
                                            TableHead::new()
                                                .label(t(loc, "report.col_year"))
                                                .theme(theme),
                                        )
                                        .child(
                                            TableHead::new()
                                                .label(t(loc, "report.external_income"))
                                                .align_right()
                                                .theme(theme),
                                        )
                                        .child(
                                            TableHead::new()
                                                .label(t(loc, "report.expenses"))
                                                .align_right()
                                                .theme(theme),
                                        )
                                        .child(
                                            TableHead::new()
                                                .label(t(loc, "report.col_net"))
                                                .align_right()
                                                .theme(theme),
                                        )
                                        .child(
                                            TableHead::new()
                                                .label(t(loc, "report.col_count"))
                                                .align_right()
                                                .theme(theme),
                                        ),
                                ),
                            )
                            .child(TableBody::new().children(
                                snap.all.yearly_history.iter().enumerate().map(|(i, y)| {
                                    TableRow::new()
                                        .last(i + 1 == snap.all.yearly_history.len())
                                        .theme(theme)
                                        .child(
                                            TableCell::new().text(y.year.to_string()).theme(theme),
                                        )
                                        .child(
                                            TableCell::new()
                                                .text(format_rwf(y.income))
                                                .align_right()
                                                .theme(theme),
                                        )
                                        .child(
                                            TableCell::new()
                                                .text(format_rwf(y.expense))
                                                .align_right()
                                                .theme(theme),
                                        )
                                        .child(
                                            TableCell::new()
                                                .text(format_rwf(y.net_flow))
                                                .align_right()
                                                .theme(theme),
                                        )
                                        .child(
                                            TableCell::new()
                                                .text(y.tx_count.to_string())
                                                .align_right()
                                                .theme(theme),
                                        )
                                }),
                            ))
                            .into_any_element()
                    },
                )),
        )
        .child(render_commitments_pair(
            &snap.all.recurring,
            &snap.all.loans,
            loc,
            is_mobile,
            theme,
        ))
        .when(snap.is_family || !snap.all.handovers.is_empty(), |d| {
            d.child(render_handover_audit_box(snap, &snap.all.handovers, theme))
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
                        CardTitle::new(t(loc, "report.projects_events_tasks_archive"))
                            .text_sm()
                            .theme(theme),
                    ),
                )
                .child(
                    CardContent::new()
                        .size(CardSize::Sm)
                        .child(render_events_and_tasks_list(
                            &snap.all.events,
                            &snap.all.tasks,
                            loc,
                            theme,
                        )),
                ),
        )
        .child(appendix_toggle_card)
        .when(include_appendix, |d| {
            d.child(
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
                                        "report.showing_rows",
                                        &[
                                            ("shown", &shown_rows.to_string()),
                                            ("total", &total_rows.to_string()),
                                        ],
                                    ))
                                    .variant(BadgeVariant::Outline)
                                    .theme(theme),
                                ),
                            )
                            .theme(theme)
                            .child(
                                CardTitle::new(t(loc, "report.ledger_appendix_title"))
                                    .text_sm()
                                    .theme(theme),
                            ),
                    )
                    .child(CardContent::new().size(CardSize::Sm).child(
                        if snap.all.full_ledger.is_empty() {
                            div()
                                .text_xs()
                                .text_color(theme.text_muted)
                                .child(t(loc, "report.no_data_in_period"))
                                .into_any_element()
                        } else {
                            Table::new("report-all-appendix-table")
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
                                                    .label(t(loc, "report.col_type"))
                                                    .theme(theme),
                                            )
                                            .child(
                                                TableHead::new()
                                                    .label(t(loc, "report.col_category"))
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
                                .child(
                                    TableBody::new().children(
                                        snap.all
                                            .full_ledger
                                            .iter()
                                            .take(shown_rows)
                                            .enumerate()
                                            .map(|(i, tx)| {
                                                let tlabel = match tx.tx_type {
                                                    TransactionType::Income => {
                                                        t(loc, "transactions.income")
                                                    }
                                                    TransactionType::Expense => {
                                                        t(loc, "transactions.expense")
                                                    }
                                                    TransactionType::Handover => {
                                                        t(loc, "transactions.handover")
                                                    }
                                                };
                                                TableRow::new()
                                                    .last(i + 1 == shown_rows)
                                                    .theme(theme)
                                                    .child(
                                                        TableCell::new()
                                                            .text(tx.date_label.clone())
                                                            .theme(theme),
                                                    )
                                                    .child(
                                                        TableCell::new().text(tlabel).theme(theme),
                                                    )
                                                    .child(
                                                        TableCell::new()
                                                            .text(tx.category.clone())
                                                            .theme(theme),
                                                    )
                                                    .child(
                                                        TableCell::new()
                                                            .text(tx.wallet_name.clone())
                                                            .theme(theme),
                                                    )
                                                    .child(
                                                        TableCell::new()
                                                            .text(format_rwf(tx.amount))
                                                            .align_right()
                                                            .theme(theme),
                                                    )
                                            }),
                                    ),
                                )
                                .into_any_element()
                        },
                    )),
            )
        })
}
