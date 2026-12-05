//! View builders for the Welcome and Login (`WELCOME BACK`) screens plus
//! shared rounded input and action button helpers.

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, Window,
    div, px, rgb,
};
use umuryango_i18n::Locale;

use super::auth::AuthResponsiveLayout;
use super::auth_inputs::AuthInputs;
use crate::RootView;
use crate::assets::AppAssets;
use crate::common::{FloatingInput, InputState, PhoneInput, Separator, Spinner, text_mask_toggle};
use crate::components::icon::{
    AppIcon, BrandMark, IconSize, IconTone, app_icon, brand_mark, brand_wordmark,
};
use crate::state::AppState;
use crate::theme::{SemanticTheme, ThemeMode};

pub(crate) const CONTROL_HEIGHT_PX: f32 = 48.0;
pub(crate) const CONTROL_RADIUS_PX: f32 = 12.0;

pub(crate) fn render_welcome_view(
    state: &AppState,
    inputs: &AuthInputs,
    layout: AuthResponsiveLayout,
    theme: &SemanticTheme,
    _window: &Window,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let is_dark = theme.mode == ThemeMode::Dark;
    let wordmark = if is_dark {
        BrandMark::TextLogoWhite
    } else {
        BrandMark::TextLogoBlack
    };
    let google_label = if state.google_oauth_pending {
        umuryango_i18n::t(state.locale, "auth.google_auth_opening")
    } else {
        umuryango_i18n::t(state.locale, "auth.continue_with_google")
    };
    let continue_label = umuryango_i18n::t(state.locale, "auth.continue_btn");
    let divider_color = divider_stroke(theme);

    div()
        .id("auth-welcome-view")
        .w_full()
        .max_w(px(360.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(layout.section_gap))
        // Brand emblem + FAMILION wordmark
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(14.0))
                .child(brand_mark(BrandMark::Logo, layout.logo_size))
                .child(brand_wordmark(wordmark, layout.wordmark_width)),
        )
        // Action stack
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(layout.form_gap))
                .child(render_google_button(
                    google_label,
                    state.is_busy || state.google_oauth_pending,
                    theme,
                    cx,
                ))
                // OR horizontal separator
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(12.0))
                        .my(px(2.0))
                        .child(
                            div()
                                .flex_1()
                                .child(Separator::horizontal().color(divider_color)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_muted)
                                .child(umuryango_i18n::t(state.locale, "auth.or")),
                        )
                        .child(
                            div()
                                .flex_1()
                                .child(Separator::horizontal().color(divider_color)),
                        ),
                )
                .child(
                    PhoneInput::new("auth-welcome-phone", &inputs.phone)
                        .disabled(state.is_busy)
                        .theme(theme),
                )
                .child(render_primary_cta(
                    "auth-welcome-continue-btn",
                    continue_label,
                    state.is_busy,
                    theme,
                    cx.listener(|this, _, _, cx| this.handle_welcome_continue(cx)),
                )),
        )
}

pub(crate) fn render_login_view(
    state: &AppState,
    inputs: &AuthInputs,
    layout: AuthResponsiveLayout,
    theme: &SemanticTheme,
    _window: &Window,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let title = umuryango_i18n::t(state.locale, "auth.welcome_back").to_uppercase();
    let submit_label = if state.is_busy {
        umuryango_i18n::t(state.locale, "auth.logging_in")
    } else {
        umuryango_i18n::t(state.locale, "auth.login_btn")
    };
    let header_gap = layout.section_gap + 22.0;

    div()
        .id("auth-login-view")
        .w_full()
        .max_w(px(360.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(header_gap))
        // Lion mark + WELCOME BACK
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(14.0))
                .child(brand_mark(BrandMark::Logo, layout.logo_size))
                .child(
                    div()
                        .w_full()
                        .text_center()
                        .text_xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child(title),
                ),
        )
        // Login fields + Login button
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(layout.form_gap))
                .child(
                    PhoneInput::new("auth-login-phone", &inputs.phone)
                        .disabled(state.is_busy)
                        .theme(theme),
                )
                .child(render_floating_password_input(
                    "auth-login-password",
                    umuryango_i18n::t(state.locale, "auth.password"),
                    &inputs.password,
                    state.is_busy,
                    state.locale,
                    theme,
                    cx,
                ))
                .child(render_primary_cta(
                    "auth-login-submit-btn",
                    submit_label,
                    state.is_busy,
                    theme,
                    cx.listener(|this, _, _, cx| this.handle_login_submit(cx)),
                )),
        )
}

fn render_google_button(
    label: String,
    disabled: bool,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let is_dark = theme.mode == ThemeMode::Dark;
    let bg = gpui_kit::white();
    let hover_bg = rgb(0xf5f3f4);
    let fg = rgb(0x0b090a);
    let border = if is_dark {
        gpui_kit::white().opacity(0.12)
    } else {
        theme.border_subtle
    };

    let mut btn = div()
        .id("auth-google-btn")
        .w_full()
        .h(px(CONTROL_HEIGHT_PX))
        .px(px(16.0))
        .rounded(px(CONTROL_RADIUS_PX))
        .border_1()
        .border_color(border)
        .bg(bg)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .font_family(theme.font_family)
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg);

    if disabled {
        btn = btn
            .opacity(0.65)
            .child(Spinner::new().size(IconSize::Sm).color(fg));
    } else {
        btn = btn
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .child(
                gpui_kit::img(AppAssets::GOOGLE_G_PATH)
                    .w(px(18.0))
                    .h(px(18.0))
                    .flex_shrink_0(),
            )
            .on_click(cx.listener(|this, _, _, cx| this.handle_google_auth(cx)));
    }

    btn.child(label)
}

pub(crate) fn render_primary_cta(
    id: &'static str,
    label: String,
    loading: bool,
    theme: &SemanticTheme,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    let hover_bg = theme.primary_hover;
    let active_bg = theme.primary_pressed;

    let mut btn = div()
        .id(id)
        .w_full()
        .h(px(CONTROL_HEIGHT_PX))
        .px(px(16.0))
        .rounded(px(CONTROL_RADIUS_PX))
        .bg(theme.primary)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .font_family(theme.font_family)
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(gpui_kit::white());

    if loading {
        btn = btn.opacity(0.75).child(
            Spinner::new()
                .size(IconSize::Sm)
                .tone(IconTone::OnPrimaryButton)
                .theme(theme),
        );
    } else {
        btn = btn
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .active(move |s| s.bg(active_bg))
            .on_click(on_click);
    }

    btn.child(label)
}

pub(crate) fn render_back_square_button(
    id: &'static str,
    disabled: bool,
    theme: &SemanticTheme,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    let bg = theme.text_primary;
    let hover_bg = bg.opacity(0.9);
    let mut btn = div()
        .id(id)
        .w(px(56.0))
        .h(px(CONTROL_HEIGHT_PX))
        .flex_shrink_0()
        .rounded(px(CONTROL_RADIUS_PX))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .child(app_icon(
            AppIcon::ArrowLeft,
            IconSize::Md,
            IconTone::OnPrimaryButton,
            theme,
        ));

    if disabled {
        btn = btn.opacity(0.55);
    } else {
        btn = btn
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .on_click(on_click);
    }

    btn
}

pub(crate) fn render_floating_text_input(
    id: &'static str,
    label: impl Into<gpui_kit::SharedString>,
    state: &Entity<InputState>,
    disabled: bool,
    theme: &SemanticTheme,
) -> FloatingInput {
    FloatingInput::new(id, label, state)
        .outlined()
        .radius(px(CONTROL_RADIUS_PX))
        .height_px(CONTROL_HEIGHT_PX)
        .horizontal_padding(14.0)
        .bg_color(field_bg_color(theme))
        .border_color(field_border_color(theme, false))
        .focus_border_color(theme.primary_hover)
        .label_bg(theme.bg_canvas)
        .ring(false)
        .disabled(disabled)
        .theme(theme)
}

pub(super) fn render_floating_password_input(
    id: &'static str,
    label: impl Into<gpui_kit::SharedString>,
    state: &Entity<InputState>,
    disabled: bool,
    locale: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> FloatingInput {
    let show_lbl = umuryango_i18n::t(locale, "auth.show_password");
    let hide_lbl = umuryango_i18n::t(locale, "auth.hide_password");

    render_floating_text_input(id, label, state, disabled, theme)
        .suffix(text_mask_toggle(id, state, show_lbl, hide_lbl, theme, cx))
}

pub(super) fn render_mode_switch_link(
    id: &'static str,
    label: String,
    theme: &SemanticTheme,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    let hover_color = theme.text_primary;
    div().w_full().pt(px(2.0)).flex().justify_center().child(
        div()
            .id(id)
            .px(px(8.0))
            .py(px(4.0))
            .text_xs()
            .text_color(theme.text_muted)
            .cursor_pointer()
            .hover(move |s| s.text_color(hover_color))
            .on_click(on_click)
            .child(label),
    )
}

pub(crate) fn field_bg_color(theme: &SemanticTheme) -> gpui_kit::Hsla {
    if theme.mode == ThemeMode::Dark {
        theme.bg_surface.opacity(0.88)
    } else {
        theme.bg_surface
    }
}

pub(crate) fn field_border_color(theme: &SemanticTheme, is_focused: bool) -> gpui_kit::Hsla {
    if is_focused {
        theme.primary_hover
    } else if theme.mode == ThemeMode::Dark {
        theme.text_primary.opacity(0.14)
    } else {
        theme.border_subtle
    }
}

pub(crate) fn divider_stroke(theme: &SemanticTheme) -> gpui_kit::Hsla {
    if theme.mode == ThemeMode::Dark {
        theme.text_primary.opacity(0.14)
    } else {
        theme.border_subtle
    }
}
