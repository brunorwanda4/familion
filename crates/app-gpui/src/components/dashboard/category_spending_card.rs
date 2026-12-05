use gpui_kit::{FontWeight, Hsla, IntoElement, ParentElement, Styled, div, px, relative};
use umuryango_i18n::{Locale, t};

use crate::common::{PieChart, PresetRadius};
use crate::theme::SemanticTheme;

/// Single category/flow breakdown row rendered in [`CategorySpendingCard`].
#[derive(Debug, Clone)]
pub struct CategorySpendingItem {
    pub name: String,
    pub compact_amount: String,
    pub share_pct: i32,
    pub value_f32: f32,
    pub color: Hsla,
}

#[derive(Clone)]
struct DonutDatum {
    value_f32: f32,
    color: Hsla,
}

/// Donut chart + breakdown bars card shared by Dashboard and Money Overview.
pub struct CategorySpendingCard;

impl CategorySpendingCard {
    pub fn render(
        chart_id: &'static str,
        total_spent_compact: &str,
        items: &[CategorySpendingItem],
        locale: Locale,
        is_mobile: bool,
        theme: &SemanticTheme,
    ) -> impl IntoElement + use<> {
        Self::render_custom(
            chart_id,
            &t(locale, "dashboard.spending_by_category_title"),
            &t(locale, "dashboard.spent_caps"),
            total_spent_compact,
            &t(locale, "dashboard.rwf_pct_header"),
            &t(locale, "dashboard.no_expenses_yet"),
            items,
            is_mobile,
            theme,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_custom(
        chart_id: &'static str,
        title: &str,
        center_caption: &str,
        total_compact: &str,
        header_right: &str,
        empty_msg: &str,
        items: &[CategorySpendingItem],
        is_mobile: bool,
        theme: &SemanticTheme,
    ) -> impl IntoElement + use<> {
        let pad = if is_mobile { 16.0 } else { 20.0 };
        let pie_data: Vec<DonutDatum> = if items.is_empty() {
            vec![DonutDatum {
                value_f32: 1.0,
                color: theme.border_subtle.opacity(0.45),
            }]
        } else {
            items
                .iter()
                .map(|item| DonutDatum {
                    value_f32: item.value_f32.max(0.01),
                    color: item.color,
                })
                .collect()
        };

        let pie = PieChart::new(pie_data)
            .id(chart_id)
            .interactive(false)
            .inner_radius(36.0)
            .outer_radius(54.0)
            .pad_angle(if items.len() > 1 { 0.03 } else { 0.0 })
            .value(|d| d.value_f32)
            .color(|d| d.color);

        div()
            .w_full()
            .h_full()
            .p(px(pad))
            .rounded(theme.radius_xl())
            .bg(theme.bg_surface)
            .border_1()
            .border_color(theme.border_subtle)
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(14.0))
            // Header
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
                            .child(title.to_string()),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(header_right.to_string()),
                    ),
            )
            // Donut + Breakdown Bars
            .child(
                div()
                    .w_full()
                    .flex_1()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(16.0))
                    // Donut with centered TOTAL/SPENT overlay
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
                                    .gap(px(1.0))
                                    .child(
                                        div()
                                            .text_size(px(9.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text_muted)
                                            .child(center_caption.to_string()),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.text_primary)
                                            .child(total_compact.to_string()),
                                    ),
                            ),
                    )
                    // Horizontal category/flow bars
                    .child(if items.is_empty() {
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(empty_msg.to_string())
                            .into_any_element()
                    } else {
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .children(items.iter().map(|cat| {
                                let pct_ratio = (cat.share_pct.clamp(0, 100) as f32) / 100.0;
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
                                            .gap(px(6.0))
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
                                                            .size(px(7.0))
                                                            .flex_shrink_0()
                                                            .rounded(PresetRadius::FULL)
                                                            .bg(cat.color),
                                                    )
                                                    .child(
                                                        div()
                                                            .min_w_0()
                                                            .flex_1()
                                                            .truncate()
                                                            .text_xs()
                                                            .text_color(theme.text_primary)
                                                            .child(cat.name.clone()),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .text_size(px(11.0))
                                                    .text_color(theme.text_muted)
                                                    .child(format!(
                                                        "{} ({}%)",
                                                        cat.compact_amount, cat.share_pct
                                                    )),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .h(px(3.5))
                                            .rounded(PresetRadius::FULL)
                                            .bg(theme.bg_elevated)
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(relative(pct_ratio))
                                                    .rounded(PresetRadius::FULL)
                                                    .bg(cat.color),
                                            ),
                                    )
                            }))
                            .into_any_element()
                    }),
            )
    }
}
