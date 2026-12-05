//! Appearance subpage: System default / Light / Dark switcher.

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div, px,
};
use umuryango_core_domain::models::ThemePreferenceMode;
use umuryango_i18n::t;

use crate::RootView;
use crate::common::{Card, CardContent, CardHeader, CardSize, CardTitle};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::state::AppState;
use crate::theme::SemanticTheme;

pub(super) fn render(
    state: &AppState,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = state.locale;
    let modes = [
        (
            ThemePreferenceMode::System,
            AppIcon::Device,
            t(loc, "settings.appearance_system"),
            t(loc, "settings.appearance_system_desc"),
            "settings-theme-system",
        ),
        (
            ThemePreferenceMode::Light,
            AppIcon::Sun,
            t(loc, "common.light_mode"),
            t(loc, "settings.light_theme_desc"),
            "settings-theme-light",
        ),
        (
            ThemePreferenceMode::Dark,
            AppIcon::Moon,
            t(loc, "common.dark_mode"),
            t(loc, "settings.dark_theme_desc"),
            "settings-theme-dark",
        ),
    ];

    div().id("settings-appearance-view").w_full().child(
        Card::new()
            .size(CardSize::Sm)
            .gap(px(10.0))
            .py(px(16.0))
            .border_1()
            .border_color(theme.border_subtle)
            .theme(theme)
            .child(
                CardHeader::new().size(CardSize::Sm).theme(theme).child(
                    CardTitle::new(t(loc, "settings.appearance_mode"))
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
                    .children(modes.into_iter().map(|(pref, icon, title, desc, row_id)| {
                        let selected = state.theme_preference == pref;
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
                            .rounded(px(10.0))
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
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_theme_preference(pref, window, cx);
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(app_icon(
                                        icon,
                                        IconSize::Md,
                                        if selected {
                                            IconTone::AccentPrimary
                                        } else {
                                            IconTone::Muted
                                        },
                                        theme,
                                    ))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.text_primary)
                                                    .child(title),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.text_muted)
                                                    .child(desc),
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
