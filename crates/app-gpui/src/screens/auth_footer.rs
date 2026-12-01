//! Auth footer bar with upward Language & Theme preferences `Popover`,
//! `Terms · Privacy` modal trigger, and the Terms & Privacy dialog.

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled,
    Window, div, px, rgb,
};
use umuryango_i18n::Locale;

use super::auth_views::{divider_stroke, field_border_color};
use crate::RootView;
use crate::common::{
    Button, ButtonSize, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader,
    DialogTitle, Popover, PopoverAlign, PopoverContent, PopoverSide, PopoverTrigger, Separator,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon, locale_flag};
use crate::state::AppState;
use crate::theme::{SemanticTheme, ThemeMode};

pub(crate) fn render_auth_footer(
    state: &AppState,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let is_dark = theme.mode == ThemeMode::Dark;
    let is_open = state.auth_prefs_open;
    let hover_color = theme.text_primary;
    let current_lang_key = match state.locale {
        Locale::En => "auth.locale_english",
        Locale::Rw => "auth.locale_kinyarwanda",
    };
    let trigger_hover_bg = if is_dark {
        rgb(0xffffff).opacity(0.08).into()
    } else {
        theme.bg_elevated.opacity(0.45)
    };
    let trigger_bg = if is_open {
        trigger_hover_bg
    } else {
        gpui_kit::transparent_black()
    };

    let trigger = PopoverTrigger::new("auth-footer-prefs-trigger").child(
        div()
            .id("auth-footer-prefs-trigger-pill")
            .h(px(30.0))
            .px(px(8.0))
            .rounded(px(8.0))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .bg(trigger_bg)
            .hover(move |s| s.bg(trigger_hover_bg))
            .child(locale_flag(state.locale, 14.0))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if is_open {
                        theme.text_primary
                    } else {
                        theme.text_muted
                    })
                    .child(umuryango_i18n::t(state.locale, current_lang_key)),
            )
            .child(app_icon(
                if is_dark { AppIcon::Moon } else { AppIcon::Sun },
                IconSize::Xs,
                IconTone::Muted,
                theme,
            ))
            .child(app_icon(
                if is_open {
                    AppIcon::ChevronUp
                } else {
                    AppIcon::ChevronDown
                },
                IconSize::Xs,
                IconTone::Muted,
                theme,
            )),
    );

    let content = PopoverContent::new()
        .side(PopoverSide::Top)
        .side_offset(8.0)
        .align(PopoverAlign::Start)
        .theme(theme)
        .w(px(236.0))
        .p(px(10.0))
        .gap(px(8.0))
        .rounded(px(14.0))
        .border_1()
        .border_color(field_border_color(theme, false))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(2.0))
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_muted)
                        .child(
                            umuryango_i18n::t(state.locale, "auth.language_label").to_uppercase(),
                        ),
                )
                .child(render_popover_option_row(
                    "auth-prefs-lang-en",
                    locale_flag(Locale::En, 16.0).into_any_element(),
                    umuryango_i18n::t(state.locale, "auth.locale_english"),
                    state.locale == Locale::En,
                    theme,
                    cx.listener(|this, _, _, cx| this.set_locale(Locale::En, cx)),
                ))
                .child(render_popover_option_row(
                    "auth-prefs-lang-rw",
                    locale_flag(Locale::Rw, 16.0).into_any_element(),
                    umuryango_i18n::t(state.locale, "auth.locale_kinyarwanda"),
                    state.locale == Locale::Rw,
                    theme,
                    cx.listener(|this, _, _, cx| this.set_locale(Locale::Rw, cx)),
                )),
        )
        .child(Separator::horizontal().color(divider_stroke(theme)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(2.0))
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_muted)
                        .child(umuryango_i18n::t(state.locale, "auth.theme_label").to_uppercase()),
                )
                .child(render_popover_option_row(
                    "auth-prefs-theme-light",
                    app_icon(
                        AppIcon::Sun,
                        IconSize::Sm,
                        if !is_dark {
                            IconTone::AccentPrimary
                        } else {
                            IconTone::Muted
                        },
                        theme,
                    )
                    .into_any_element(),
                    umuryango_i18n::t(state.locale, "common.light_mode"),
                    !is_dark,
                    theme,
                    cx.listener(|this, _, _, cx| this.set_theme_mode(false, cx)),
                ))
                .child(render_popover_option_row(
                    "auth-prefs-theme-dark",
                    app_icon(
                        AppIcon::Moon,
                        IconSize::Sm,
                        if is_dark {
                            IconTone::AccentPrimary
                        } else {
                            IconTone::Muted
                        },
                        theme,
                    )
                    .into_any_element(),
                    umuryango_i18n::t(state.locale, "common.dark_mode"),
                    is_dark,
                    theme,
                    cx.listener(|this, _, _, cx| this.set_theme_mode(true, cx)),
                )),
        );

    div()
        .id("auth-terms-privacy-footer")
        .w_full()
        .flex()
        .justify_center()
        .child(
            div()
                .w_full()
                .max_w(px(360.0))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap_x(px(12.0))
                .gap_y(px(8.0))
                .child(
                    Popover::new("auth-footer-prefs-popover")
                        .open(is_open)
                        .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                            this.state.auth_prefs_open = *open;
                            cx.notify();
                        }))
                        .trigger(trigger)
                        .content(content),
                )
                .child(
                    div()
                        .id("auth-terms-privacy-trigger")
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(8.0))
                        .text_xs()
                        .text_color(theme.text_muted)
                        .cursor_pointer()
                        .hover(move |s| s.text_color(hover_color))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.auth_prefs_open = false;
                            this.state.show_terms_dialog = true;
                            cx.notify();
                        }))
                        .child(umuryango_i18n::t(state.locale, "auth.terms_privacy")),
                ),
        )
}

fn render_popover_option_row(
    id: &'static str,
    leading: AnyElement,
    label: String,
    active: bool,
    theme: &SemanticTheme,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    let is_dark = theme.mode == ThemeMode::Dark;
    let active_bg = theme.primary.opacity(if is_dark { 0.18 } else { 0.10 });
    let hover_bg = if is_dark {
        rgb(0xffffff).opacity(0.06).into()
    } else {
        theme.bg_elevated.opacity(0.45)
    };

    div()
        .id(id)
        .w_full()
        .h(px(34.0))
        .px(px(8.0))
        .rounded(px(8.0))
        .bg(if active {
            active_bg
        } else {
            gpui_kit::transparent_black()
        })
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .cursor_pointer()
        .hover(move |s| s.bg(if active { active_bg } else { hover_bg }))
        .on_click(on_click)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(leading)
                .child(
                    div()
                        .text_xs()
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if active {
                            theme.text_primary
                        } else {
                            theme.text_secondary
                        })
                        .child(label),
                ),
        )
        .children(
            active.then(|| app_icon(AppIcon::Check, IconSize::Xs, IconTone::AccentPrimary, theme)),
        )
}

pub(crate) fn render_terms_dialog(
    state: &AppState,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let close_label = umuryango_i18n::t(state.locale, "common.close");
    Dialog::new("auth-terms-dialog")
        .open(state.show_terms_dialog)
        .on_open_change(cx.listener(|this, open: &bool, _, cx| {
            this.state.show_terms_dialog = *open;
            cx.notify();
        }))
        .content(
            DialogContent::new("auth-terms-dialog-content")
                .rounded(px(14.0))
                .theme(theme)
                .child(
                    DialogHeader::new()
                        .child(
                            DialogTitle::new(umuryango_i18n::t(
                                state.locale,
                                "auth.terms_dialog_title",
                            ))
                            .theme(theme),
                        )
                        .child(
                            DialogDescription::new(umuryango_i18n::t(
                                state.locale,
                                "auth.terms_dialog_body",
                            ))
                            .theme(theme),
                        ),
                )
                .child(
                    DialogFooter::new().theme(theme).child(
                        Button::new("auth-terms-close-btn")
                            .size(ButtonSize::Sm)
                            .rounded(px(10.0))
                            .label(close_label)
                            .theme(theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.show_terms_dialog = false;
                                cx.notify();
                            })),
                    ),
                ),
        )
}
