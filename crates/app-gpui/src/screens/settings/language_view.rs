//! Language subpage: switch between English (`en`) and Ikinyarwanda (`rw`).

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div, px,
};
use umuryango_i18n::{Locale, t};

use crate::RootView;
use crate::common::{Card, CardContent, CardHeader, CardSize, CardTitle};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon, locale_flag};
use crate::state::AppState;
use crate::theme::SemanticTheme;

pub(super) fn render(
    state: &AppState,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = state.locale;
    let options = [
        (
            Locale::En,
            "settings-lang-en",
            t(loc, "auth.locale_english"),
            "English (Rwanda & Diaspora)",
        ),
        (
            Locale::Rw,
            "settings-lang-rw",
            t(loc, "auth.locale_kinyarwanda"),
            "Ikinyarwanda (Ururimi kavukire)",
        ),
    ];

    div().id("settings-language-view").w_full().child(
        Card::new()
            .size(CardSize::Sm)
            .gap(px(10.0))
            .py(px(16.0))
            .border_1()
            .border_color(theme.border_subtle)
            .theme(theme)
            .child(
                CardHeader::new().size(CardSize::Sm).theme(theme).child(
                    CardTitle::new(t(loc, "settings.language"))
                        .text_base()
                        .theme(theme),
                ),
            )
            .child(
                CardContent::new()
                    .size(CardSize::Sm)
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(options.into_iter().map(|(target, row_id, label, sub)| {
                        let selected = loc == target;
                        let border = if selected {
                            theme.accent_primary
                        } else {
                            theme.border_subtle
                        };
                        let hover_bg = theme.bg_surface;
                        div()
                            .id(row_id)
                            .w_full()
                            .p(px(12.0))
                            .rounded(theme.radius_lg())
                            .bg(theme.bg_canvas)
                            .border_1()
                            .border_color(border)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_locale(target, cx);
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(locale_flag(target, 24.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.text_primary)
                                                    .child(label),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.text_muted)
                                                    .child(sub),
                                            ),
                                    ),
                            )
                            .children(selected.then(|| {
                                app_icon(
                                    AppIcon::Check,
                                    IconSize::Md,
                                    IconTone::AccentPrimary,
                                    theme,
                                )
                            }))
                    })),
            ),
    )
}
