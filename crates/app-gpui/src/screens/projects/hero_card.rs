//! Top summary hero card for the Projects planning board (`PROJECTS & SAVINGS COMMITTED`).

use gpui_kit::{FontWeight, IntoElement, ParentElement, Styled, div, px};
use umuryango_i18n::{Locale, t};

use crate::theme::SemanticTheme;

use super::metrics::ProjectsHeroViewModel;

pub struct ProjectsHeroCard;

impl ProjectsHeroCard {
    pub fn render(
        hero: &ProjectsHeroViewModel,
        locale: Locale,
        is_mobile: bool,
        theme: &SemanticTheme,
    ) -> impl IntoElement + use<> {
        let pad = if is_mobile { 16.0 } else { 20.0 };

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
            // Header row: caption caps + "% Funded"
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
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text_muted)
                            .child(hero.caption_caps.clone()),
                    )
                    .children(hero.has_savings_targets.then(|| {
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.income_color)
                            .child(hero.funded_pct_text.clone())
                    })),
            )
            // Hero primary amount + combined target subtitle
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(if is_mobile { 26.0 } else { 30.0 }))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_primary)
                            .child(hero.saved_total_text.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(hero.target_sub_text.clone()),
                    ),
            )
            // 3 equal KPI mini-tiles: SAVED | REMAINING | UPCOMING
            .child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(3)
                    .gap(px(10.0))
                    .child(render_stat_tile(
                        &t(locale, "projects.saved_caps"),
                        &hero.saved_compact,
                        theme.income_color,
                        theme,
                    ))
                    .child(render_stat_tile(
                        &t(locale, "projects.remaining_caps"),
                        &hero.remaining_compact,
                        theme.expense_color,
                        theme,
                    ))
                    .child(render_stat_tile(
                        &t(locale, "projects.upcoming_caps"),
                        &hero.upcoming_label,
                        theme.text_primary,
                        theme,
                    )),
            )
    }
}

fn render_stat_tile(
    label: &str,
    value: &str,
    value_color: gpui_kit::Hsla,
    theme: &SemanticTheme,
) -> impl IntoElement + use<> {
    div()
        .min_w_0()
        .py(px(12.0))
        .px(px(8.0))
        .rounded(theme.radius_lg())
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .child(
            div()
                .w_full()
                .truncate()
                .text_center()
                .text_size(px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_muted)
                .child(label.to_string()),
        )
        .child(
            div()
                .w_full()
                .truncate()
                .text_center()
                .text_size(px(15.0))
                .font_weight(FontWeight::BOLD)
                .text_color(value_color)
                .child(value.to_string()),
        )
}
