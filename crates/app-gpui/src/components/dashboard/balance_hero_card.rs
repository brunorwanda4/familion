use gpui_kit::{FontWeight, Hsla, IntoElement, ParentElement, Styled, div, px};

use crate::common::PresetRadius;
use crate::theme::SemanticTheme;

/// Immutable view-model for [`BalanceHeroCard`].
#[derive(Debug, Clone)]
pub struct BalanceHeroData {
    pub caption_caps: String,
    pub total_balance_text: String,
    pub subtitle: String,
    pub saved_badge_text: String,
    pub saved_is_positive: bool,
    pub income_label: String,
    pub income_value_text: String,
    pub income_sub_text: String,
    pub expenses_label: String,
    pub expenses_value_text: String,
    pub expenses_sub_text: String,
    pub savings_label: String,
    pub savings_value_text: String,
    pub savings_sub_text: String,
    pub savings_is_positive: bool,
}

/// Top balance summary card with 3 inline stat tiles (`Income`, `Expenses`, `Savings`).
pub struct BalanceHeroCard;

impl BalanceHeroCard {
    pub fn render(
        data: &BalanceHeroData,
        is_mobile: bool,
        theme: &SemanticTheme,
    ) -> impl IntoElement + use<> {
        Self::render_with_style(data, None, false, is_mobile, theme)
    }

    pub fn render_with_style(
        data: &BalanceHeroData,
        period_badge: Option<&str>,
        centered_tiles: bool,
        is_mobile: bool,
        theme: &SemanticTheme,
    ) -> impl IntoElement + use<> {
        let pad = if is_mobile { 16.0 } else { 20.0 };
        let saved_color = if data.saved_is_positive {
            theme.income_color
        } else {
            theme.expense_color
        };
        let savings_sub_color = if data.savings_is_positive {
            theme.income_color
        } else {
            theme.expense_color
        };
        let savings_value_color = if centered_tiles {
            savings_sub_color
        } else {
            theme.text_primary
        };

        let show_subtitle_row =
            !data.subtitle.trim().is_empty() || !data.saved_badge_text.trim().is_empty();

        div()
            .w_full()
            .p(px(pad))
            .rounded(PresetRadius::XL)
            .bg(theme.bg_surface)
            .border_1()
            .border_color(theme.border_subtle)
            .flex()
            .flex_col()
            .gap(px(14.0))
            // Header stack: caption + optional period badge + large RWF figure + optional subtitle / saved rate
            .child(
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
                                    .min_w_0()
                                    .flex_1()
                                    .truncate()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text_muted)
                                    .child(data.caption_caps.clone()),
                            )
                            .children(period_badge.map(|badge| {
                                div()
                                    .flex_shrink_0()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.income_color)
                                    .child(badge.to_string())
                            })),
                    )
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_size(px(if is_mobile { 26.0 } else { 30.0 }))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_primary)
                            .child(data.total_balance_text.clone()),
                    )
                    .children(show_subtitle_row.then(|| {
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
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .child(data.subtitle.clone()),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(saved_color)
                                    .child(data.saved_badge_text.clone()),
                            )
                    })),
            )
            // 3 equal stat tiles (Income | Expenses | Savings)
            .child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(3)
                    .gap(px(if is_mobile { 8.0 } else { 12.0 }))
                    .child(render_stat_tile(
                        &data.income_label,
                        &data.income_value_text,
                        &data.income_sub_text,
                        theme.income_color,
                        theme.text_muted,
                        centered_tiles,
                        is_mobile,
                        theme,
                    ))
                    .child(render_stat_tile(
                        &data.expenses_label,
                        &data.expenses_value_text,
                        &data.expenses_sub_text,
                        theme.expense_color,
                        theme.text_muted,
                        centered_tiles,
                        is_mobile,
                        theme,
                    ))
                    .child(render_stat_tile(
                        &data.savings_label,
                        &data.savings_value_text,
                        &data.savings_sub_text,
                        savings_value_color,
                        savings_sub_color,
                        centered_tiles,
                        is_mobile,
                        theme,
                    )),
            )
    }
}

#[allow(clippy::too_many_arguments)]
fn render_stat_tile(
    label: &str,
    value: &str,
    sub: &str,
    value_color: Hsla,
    sub_color: Hsla,
    centered: bool,
    is_mobile: bool,
    theme: &SemanticTheme,
) -> impl IntoElement + use<> {
    let mut label_el = div()
        .w_full()
        .truncate()
        .text_size(px(11.0))
        .text_color(theme.text_muted)
        .child(label.to_string());

    let mut value_el = div()
        .w_full()
        .truncate()
        .text_size(px(if is_mobile { 14.0 } else { 16.0 }))
        .font_weight(FontWeight::BOLD)
        .text_color(value_color)
        .child(value.to_string());

    if centered {
        label_el = label_el.text_center();
        value_el = value_el.text_center();
    }

    let mut tile = div()
        .min_w_0()
        .p(px(if is_mobile { 10.0 } else { 12.0 }))
        .rounded(PresetRadius::LG)
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_subtle.opacity(0.85))
        .flex()
        .flex_col()
        .gap(px(4.0));

    if centered {
        tile = tile.items_center();
    }

    tile = tile.child(label_el).child(value_el);

    if !sub.trim().is_empty() {
        let mut sub_el = div()
            .w_full()
            .truncate()
            .text_size(px(10.0))
            .text_color(sub_color)
            .child(sub.to_string());
        if centered {
            sub_el = sub_el.text_center();
        }
        tile = tile.child(sub_el);
    }

    tile
}
