//! Amber summary highlight banner used on Money -> Commit -> Handovers.

use gpui_kit::{FontWeight, IntoElement, ParentElement, Styled, div, px};

use crate::common::PresetRadius;
use crate::theme::SemanticTheme;

pub struct SummaryHighlightBanner;

impl SummaryHighlightBanner {
    pub fn render(
        caption_caps: &str,
        value_text: &str,
        badge_text: &str,
        is_mobile: bool,
        theme: &SemanticTheme,
    ) -> impl IntoElement + use<> {
        let pad = if is_mobile { 16.0 } else { 20.0 };

        div()
            .w_full()
            .p(px(pad))
            .rounded(PresetRadius::XL)
            .bg(theme.warning_color.opacity(0.08))
            .border_1()
            .border_color(theme.warning_color.opacity(0.75))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.warning_color)
                            .child(caption_caps.to_string()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(if is_mobile { 22.0 } else { 24.0 }))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_primary)
                            .child(value_text.to_string()),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(PresetRadius::MD)
                    .bg(theme.warning_color.opacity(0.06))
                    .border_1()
                    .border_color(theme.warning_color.opacity(0.65))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.warning_color)
                    .child(badge_text.to_string()),
            )
    }
}
