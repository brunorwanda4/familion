//! Reusable Cashflow grouped-bar and Category Donut + Progress breakdown charts for Reports.

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString, Styled, div,
    px,
};
use rust_decimal::Decimal;
use umuryango_core_domain::models::CategoryKind;
use umuryango_i18n::{Locale, t, t_args};

use crate::RootView;
use crate::common::{
    Badge, BadgeVariant, Button, ButtonSize, ButtonVariant, Card, CardAction, CardContent,
    CardDescription, CardHeader, CardSize, CardTitle, Empty, EmptyDescription, EmptyHeader,
    EmptyMedia, PieChart, Progress,
};
use crate::components::icon::AppIcon;
use crate::screens::dashboard::formatters::format_rwf;
use crate::theme::SemanticTheme;

use super::types::{CashflowBucket, CategorySlice};

#[derive(Clone)]
struct DonutDatum {
    value_f32: f32,
    color: gpui_kit::Hsla,
}

#[allow(clippy::too_many_arguments)]
pub fn render_cashflow_bars_card(
    id: &'static str,
    title: String,
    subtitle: String,
    y_ticks: &[String; 4],
    bars: &[CashflowBucket],
    locale: Locale,
    is_mobile: bool,
    theme: &SemanticTheme,
) -> impl IntoElement + use<> {
    let chart_h = if is_mobile { 132.0 } else { 156.0 };
    let bar_w = if bars.len() >= 10 {
        if is_mobile { 5.5 } else { 8.0 }
    } else if bars.len() >= 6 {
        if is_mobile { 8.0 } else { 11.0 }
    } else if is_mobile {
        12.0
    } else {
        16.0
    };
    let y_col_w = 48.0;

    div().id(id).w_full().child(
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
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    Badge::new(t(locale, "money_page.legend_income"))
                                        .variant(BadgeVariant::Outline)
                                        .text_color(theme.income_color)
                                        .border_color(theme.income_color)
                                        .theme(theme),
                                )
                                .child(
                                    Badge::new(t(locale, "money_page.legend_expenses"))
                                        .variant(BadgeVariant::Outline)
                                        .text_color(theme.primary)
                                        .border_color(theme.primary)
                                        .theme(theme),
                                ),
                        ),
                    )
                    .theme(theme)
                    .child(CardTitle::new(title).text_sm().theme(theme))
                    .child(CardDescription::new(subtitle).text_xs().theme(theme)),
            )
            .child(
                CardContent::new().size(CardSize::Sm).child(
                    div()
                        .w_full()
                        .p(px(12.0))
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(theme.border_subtle.opacity(0.65))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w_full()
                                .h(px(chart_h))
                                .flex()
                                .flex_row()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .w(px(y_col_w))
                                        .h_full()
                                        .flex_shrink_0()
                                        .flex()
                                        .flex_col()
                                        .justify_between()
                                        .items_end()
                                        .children(y_ticks.iter().map(|tick| {
                                            div()
                                                .text_size(px(10.0))
                                                .text_color(theme.text_muted)
                                                .child(tick.clone())
                                        })),
                                )
                                .child(
                                    div()
                                        .relative()
                                        .flex_1()
                                        .h_full()
                                        .child(
                                            div()
                                                .absolute()
                                                .inset_0()
                                                .flex()
                                                .flex_col()
                                                .justify_between()
                                                .children((0..4).map(|_| {
                                                    div()
                                                        .w_full()
                                                        .h(px(1.0))
                                                        .bg(theme.border_subtle.opacity(0.35))
                                                })),
                                        )
                                        .child(
                                            div()
                                                .relative()
                                                .w_full()
                                                .h_full()
                                                .px(px(4.0))
                                                .flex()
                                                .flex_row()
                                                .justify_around()
                                                .items_end()
                                                .children(bars.iter().map(|b| {
                                                    let inc_h = if b.has_inflow {
                                                        (b.inflow_ratio.clamp(0.0, 1.0) * chart_h)
                                                            .max(4.0)
                                                    } else {
                                                        2.0
                                                    };
                                                    let out_h = if b.has_outflow {
                                                        (b.outflow_ratio.clamp(0.0, 1.0) * chart_h)
                                                            .max(4.0)
                                                    } else {
                                                        2.0
                                                    };
                                                    div()
                                                        .h_full()
                                                        .flex()
                                                        .flex_row()
                                                        .items_end()
                                                        .gap(px(3.0))
                                                        .child(div().w(px(bar_w)).h(px(inc_h)).bg(
                                                            if b.has_inflow {
                                                                theme.income_color
                                                            } else {
                                                                theme.border_subtle.opacity(0.35)
                                                            },
                                                        ))
                                                        .child(div().w(px(bar_w)).h(px(out_h)).bg(
                                                            if b.has_outflow {
                                                                theme.primary
                                                            } else {
                                                                theme.border_subtle.opacity(0.35)
                                                            },
                                                        ))
                                                })),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .pl(px(y_col_w + 10.0))
                                .pr(px(4.0))
                                .flex()
                                .flex_row()
                                .justify_around()
                                .children(bars.iter().map(|b| {
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(theme.text_muted)
                                        .child(b.label.clone())
                                })),
                        ),
                ),
            ),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_category_breakdown_card(
    id: &'static str,
    title: String,
    kind: CategoryKind,
    slices: &[CategorySlice],
    show_toggle: bool,
    locale: Locale,
    is_mobile: bool,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let total_amount: Decimal = slices.iter().map(|s| s.amount).sum();
    let prev_total: Decimal = slices.iter().filter_map(|s| s.prev_amount).sum();
    let overall_delta_text = if prev_total > Decimal::ZERO {
        let pct = (((total_amount - prev_total) * Decimal::from(100)) / prev_total)
            .round()
            .to_string();
        let signed = if total_amount >= prev_total {
            format!("+{pct}%")
        } else {
            format!("{pct}%")
        };
        t_args(locale, "report.vs_prev_month", &[("delta", &signed)])
    } else {
        t(locale, "report.vs_prev_na")
    };

    let center_caption = match kind {
        CategoryKind::Expense => t(locale, "report.toggle_expenses"),
        CategoryKind::Income => t(locale, "report.toggle_income"),
    };

    let pie_data: Vec<DonutDatum> = if slices.is_empty() {
        vec![DonutDatum {
            value_f32: 1.0,
            color: theme.border_subtle.opacity(0.45),
        }]
    } else {
        slices
            .iter()
            .map(|item| DonutDatum {
                value_f32: item.value_f32.max(0.01),
                color: item.color,
            })
            .collect()
    };

    let pie = PieChart::new(pie_data)
        .id(SharedString::from(format!("{id}-pie")))
        .interactive(false)
        .inner_radius(36.0)
        .outer_radius(54.0)
        .pad_angle(if slices.len() > 1 { 0.03 } else { 0.0 })
        .value(|d| d.value_f32)
        .color(|d| d.color);

    let header_action = if show_toggle {
        Some(
            CardAction::new().child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(4.0))
                    .child(
                        Button::new(SharedString::from(format!("{id}-toggle-exp")))
                            .variant(if kind == CategoryKind::Expense {
                                ButtonVariant::Default
                            } else {
                                ButtonVariant::Outline
                            })
                            .size(ButtonSize::Xs)
                            .label(t(locale, "report.toggle_expenses"))
                            .theme(theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_report_category_kind(CategoryKind::Expense, cx);
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id}-toggle-inc")))
                            .variant(if kind == CategoryKind::Income {
                                ButtonVariant::Default
                            } else {
                                ButtonVariant::Outline
                            })
                            .size(ButtonSize::Xs)
                            .label(t(locale, "report.toggle_income"))
                            .theme(theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_report_category_kind(CategoryKind::Income, cx);
                            })),
                    ),
            ),
        )
    } else {
        None
    };

    let mut header = CardHeader::new()
        .size(CardSize::Sm)
        .theme(theme)
        .child(CardTitle::new(title).text_sm().theme(theme))
        .child(
            CardDescription::new(overall_delta_text)
                .text_xs()
                .theme(theme),
        );
    if let Some(act) = header_action {
        header = header.action(act);
    }

    div().id(id).w_full().child(
        Card::new()
            .size(CardSize::Sm)
            .w_full()
            .border_1()
            .border_color(theme.border_subtle)
            .theme(theme)
            .child(header)
            .child(
                CardContent::new()
                    .size(CardSize::Sm)
                    .child(if slices.is_empty() {
                        Empty::new()
                            .p(px(20.0))
                            .theme(theme)
                            .child(
                                EmptyHeader::new()
                                    .child(EmptyMedia::from_icon(AppIcon::Reports).theme(theme))
                                    .child(
                                        EmptyDescription::new(t(
                                            locale,
                                            "report.no_categories_in_period",
                                        ))
                                        .theme(theme),
                                    ),
                            )
                            .into_any_element()
                    } else {
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(14.0))
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(if is_mobile { 12.0 } else { 18.0 }))
                                    .child(
                                        div()
                                            .relative()
                                            .size(px(116.0))
                                            .flex_shrink_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(div().size_full().child(pie))
                                            .child(
                                                div()
                                                    .absolute()
                                                    .inset_0()
                                                    .flex()
                                                    .flex_col()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(
                                                        div()
                                                            .text_size(px(9.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(theme.text_muted)
                                                            .child(center_caption),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(theme.text_primary)
                                                            .child(format_rwf(total_amount)),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(10.0))
                                            .children(slices.iter().map(|cat| {
                                                let delta_badge = cat.delta_pct.map(|pct| {
                                                    let label = if pct >= 0.0 {
                                                        format!("+{pct:.1}%")
                                                    } else {
                                                        format!("{pct:.1}%")
                                                    };
                                                    let col = if pct > 0.0
                                                        && kind == CategoryKind::Expense
                                                    {
                                                        theme.expense_color
                                                    } else {
                                                        theme.income_color
                                                    };
                                                    Badge::new(label)
                                                        .variant(BadgeVariant::Outline)
                                                        .text_color(col)
                                                        .border_color(col)
                                                        .theme(theme)
                                                });
                                                div()
                                                    .w_full()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(4.0))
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
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap(px(6.0))
                                                                    .min_w_0()
                                                                    .flex_1()
                                                                    .child(
                                                                        div()
                                                                            .size(px(8.0))
                                                                            .bg(cat.color),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .truncate()
                                                                            .text_xs()
                                                                            .font_weight(
                                                                                FontWeight::MEDIUM,
                                                                            )
                                                                            .text_color(
                                                                                theme.text_primary,
                                                                            )
                                                                            .child(
                                                                                cat.name.clone(),
                                                                            ),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap(px(6.0))
                                                                    .flex_shrink_0()
                                                                    .when_some(
                                                                        delta_badge,
                                                                        |d, b| d.child(b),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(
                                                                                theme.text_muted,
                                                                            )
                                                                            .child(format!(
                                                                                "{} ({}%)",
                                                                                cat.compact_amount,
                                                                                cat.share_pct
                                                                            )),
                                                                    ),
                                                            ),
                                                    )
                                                    .child(
                                                        Progress::new(
                                                            cat.share_pct.clamp(0, 100) as f32
                                                        )
                                                        .indicator_color(cat.color)
                                                        .theme(theme),
                                                    )
                                            })),
                                    ),
                            )
                            .into_any_element()
                    }),
            ),
    )
}
