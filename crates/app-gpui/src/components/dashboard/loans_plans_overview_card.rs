use gpui_kit::{
    Context, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use umuryango_i18n::{Locale, t};

use crate::RootView;
use crate::common::{PresetRadius, ProgressIndicator, ProgressTrack};
use crate::state::Screen;
use crate::theme::SemanticTheme;

/// Single summary box (`Payments` or `Loans`) inside [`LoansPlansOverviewCard`].
#[derive(Debug, Clone)]
pub struct LoansOverviewBox {
    pub label: String,
    pub amount_text: String,
    pub subtitle: String,
}

/// Loans & monthly expense/income ratio card for both Family and Personal dashboards.
pub struct LoansPlansOverviewCard;

impl LoansPlansOverviewCard {
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        id: &'static str,
        title: &str,
        payments_box: &LoansOverviewBox,
        loans_box: &LoansOverviewBox,
        expense_ratio_pct: i32,
        income_ratio_pct: i32,
        locale: Locale,
        is_mobile: bool,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let pad = if is_mobile { 16.0 } else { 20.0 };
        let expense_label = t(locale, "dashboard.total_month_expense_pct")
            .replace("{pct}", &expense_ratio_pct.to_string());
        let income_label = t(locale, "dashboard.total_month_income_pct")
            .replace("{pct}", &income_ratio_pct.to_string());

        div()
            .id(id)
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
                    .truncate()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text_primary)
                    .child(title.to_string()),
            )
            // Two equal bordered summary boxes (Payments | Loans)
            .child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(2)
                    .gap(px(10.0))
                    .child(render_summary_box(
                        format!("{id}-payments"),
                        payments_box,
                        theme.income_color,
                        theme,
                        cx,
                    ))
                    .child(render_summary_box(
                        format!("{id}-loans"),
                        loans_box,
                        theme.expense_color,
                        theme,
                        cx,
                    )),
            )
            // Two monthly ratio progress bars
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(render_ratio_bar(
                        &expense_label,
                        expense_ratio_pct,
                        theme.expense_color,
                        theme,
                    ))
                    .child(render_ratio_bar(
                        &income_label,
                        income_ratio_pct,
                        theme.income_color,
                        theme,
                    )),
            )
    }
}

fn render_summary_box(
    id: String,
    box_data: &LoansOverviewBox,
    accent: Hsla,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    div()
        .id(id)
        .min_w_0()
        .p(px(12.0))
        .rounded(theme.radius_lg())
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(accent.opacity(0.65))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .cursor_pointer()
        .hover(|s| s.border_color(accent))
        .on_click(cx.listener(|this, _, _, cx| {
            this.select_screen(Screen::Loans, cx);
        }))
        .child(
            div()
                .w_full()
                .truncate()
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(accent)
                .child(box_data.label.clone()),
        )
        .child(
            div()
                .w_full()
                .truncate()
                .text_base()
                .font_weight(FontWeight::BOLD)
                .text_color(theme.text_primary)
                .child(box_data.amount_text.clone()),
        )
        .child(
            div()
                .w_full()
                .truncate()
                .text_size(px(10.5))
                .text_color(theme.text_muted)
                .child(box_data.subtitle.clone()),
        )
}

fn render_ratio_bar(
    label: &str,
    pct: i32,
    fill_color: Hsla,
    theme: &SemanticTheme,
) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .w_full()
                .truncate()
                .text_xs()
                .text_color(theme.text_secondary)
                .child(label.to_string()),
        )
        .child(
            ProgressTrack::new()
                .h(px(4.0))
                .rounded(PresetRadius::FULL)
                .bg(theme.bg_elevated)
                .theme(theme)
                .child(
                    ProgressIndicator::new(pct.clamp(0, 100) as f32)
                        .color(fill_color)
                        .rounded(PresetRadius::FULL)
                        .theme(theme),
                ),
        )
}
