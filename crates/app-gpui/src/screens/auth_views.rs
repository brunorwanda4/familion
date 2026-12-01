//! View builders for the Welcome, Login (`WELCOME BACK`), 3-Step Register (`CREATE ACCOUNT`),
//! rounded input controls, and Terms & Privacy modal dialog.

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, ElementId, Entity, Focusable as _, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Styled, Window, div, px, rgb,
};
use umuryango_i18n::{Locale, Translator, terms};

use super::auth::AuthResponsiveLayout;
use super::auth_inputs::AuthInputs;
use crate::RootView;
use crate::assets::AppAssets;
use crate::common::{
    Button, ButtonSize, Checkbox, Dialog, DialogContent, DialogDescription, DialogFooter,
    DialogHeader, DialogTitle, Input, InputState, Separator, Spinner,
};
use crate::components::icon::{
    BrandMark, IconSize, IconTone, brand_mark, brand_wordmark, locale_flag,
};
use crate::state::{AppState, AuthViewMode};
use crate::theme::{SemanticTheme, ThemeMode};

const CONTROL_HEIGHT_PX: f32 = 48.0;
const CONTROL_RADIUS_PX: f32 = 12.0;

pub(crate) fn render_welcome_view(
    state: &AppState,
    inputs: &AuthInputs,
    layout: AuthResponsiveLayout,
    theme: &SemanticTheme,
    window: &Window,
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
                .child(render_rw_phone_input(
                    "auth-welcome-phone",
                    &inputs.phone,
                    theme,
                    window,
                    cx,
                ))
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
    window: &Window,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let title = umuryango_i18n::t(state.locale, "auth.welcome_back").to_uppercase();
    let submit_label = if state.is_busy {
        umuryango_i18n::t(state.locale, "auth.logging_in")
    } else {
        umuryango_i18n::t(state.locale, "auth.login_btn")
    };

    div()
        .id("auth-login-view")
        .w_full()
        .max_w(px(360.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(layout.section_gap))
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
                .child(render_rw_phone_input(
                    "auth-login-phone",
                    &inputs.phone,
                    theme,
                    window,
                    cx,
                ))
                .child(render_rounded_password_input(
                    "auth-login-password",
                    &inputs.password,
                    state.locale,
                    theme,
                    window,
                    cx,
                ))
                .child(render_primary_cta(
                    "auth-login-submit-btn",
                    submit_label,
                    state.is_busy,
                    theme,
                    cx.listener(|this, _, _, cx| this.handle_login_submit(cx)),
                ))
                .child(render_mode_switch_link(
                    "auth-login-to-register",
                    umuryango_i18n::t(state.locale, "auth.switch_to_register"),
                    theme,
                    cx.listener(|this, _, _, cx| {
                        this.state.auth_register_step = 1;
                        this.set_auth_view_mode(AuthViewMode::Register, cx);
                    }),
                )),
        )
}

pub(crate) fn render_register_view(
    state: &AppState,
    inputs: &AuthInputs,
    layout: AuthResponsiveLayout,
    theme: &SemanticTheme,
    window: &Window,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let step = state.auth_register_step.clamp(1, 3);
    let title = Translator::t(state.locale, terms::REGISTER_TITLE, None).to_uppercase();
    let step_caption = umuryango_i18n::t_args(
        state.locale,
        "auth.step_of",
        &[("step", &step.to_string()), ("total", "3")],
    );

    let step_body = match step {
        1 => render_register_step_1(state, inputs, layout.form_gap, theme, window, cx)
            .into_any_element(),
        2 => render_register_step_2(state, layout.form_gap, theme, cx).into_any_element(),
        _ => render_register_step_3(state, inputs, layout.form_gap, theme, window, cx)
            .into_any_element(),
    };

    div()
        .id("auth-register-view")
        .w_full()
        .max_w(px(360.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(layout.section_gap))
        // CREATE ACCOUNT + 3-segment progress bar
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .w_full()
                        .text_center()
                        .text_xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child(title),
                )
                .child(render_step_progress_bar(step, theme, cx))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child(step_caption),
                ),
        )
        .child(step_body)
}

fn render_register_step_1(
    state: &AppState,
    inputs: &AuthInputs,
    form_gap: f32,
    theme: &SemanticTheme,
    window: &Window,
    cx: &Context<RootView>,
) -> impl IntoElement {
    div()
        .id("auth-register-step-1")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(form_gap))
        .child(render_rounded_text_input(
            "auth-register-full-name",
            &inputs.full_name,
            theme,
            window,
            cx,
        ))
        .child(render_rw_phone_input(
            "auth-register-phone",
            &inputs.phone,
            theme,
            window,
            cx,
        ))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .px(px(2.0))
                .child(
                    Checkbox::new("auth-register-terms-checkbox")
                        .box_radius(px(5.0))
                        .checked(state.auth_terms_accepted)
                        .label(umuryango_i18n::t(state.locale, "auth.terms_and_conditions"))
                        .theme(theme)
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.state.auth_terms_accepted = *checked;
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .id("auth-step1-terms-preview")
                        .text_xs()
                        .text_color(theme.accent_primary)
                        .underline()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.show_terms_dialog = true;
                            cx.notify();
                        }))
                        .child(umuryango_i18n::t(state.locale, "common.view")),
                ),
        )
        .child(render_primary_cta(
            "auth-register-step1-next-btn",
            umuryango_i18n::t(state.locale, "auth.next_btn"),
            state.is_busy,
            theme,
            cx.listener(|this, _, _, cx| this.handle_register_next_step(cx)),
        ))
        .child(render_mode_switch_link(
            "auth-register-to-login",
            umuryango_i18n::t(state.locale, "auth.switch_to_login"),
            theme,
            cx.listener(|this, _, _, cx| this.set_auth_view_mode(AuthViewMode::Login, cx)),
        ))
}

fn render_register_step_2(
    state: &AppState,
    form_gap: f32,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let options = [
        (
            "MALE",
            Translator::t(state.locale, terms::GENDER_MALE, None),
        ),
        (
            "FEMALE",
            Translator::t(state.locale, terms::GENDER_FEMALE, None),
        ),
        (
            "OTHER",
            umuryango_i18n::t(state.locale, "auth.gender_other"),
        ),
    ];

    div()
        .id("auth-register-step-2")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(form_gap))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_secondary)
                .child(Translator::t(state.locale, terms::GENDER, None)),
        )
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(options.into_iter().map(|(value, label)| {
                    let selected = state.auth_gender.eq_ignore_ascii_case(value);
                    let border = if selected {
                        theme.primary_hover
                    } else {
                        field_border_color(theme, false)
                    };
                    let bg = if selected {
                        theme.accent_primary.opacity(0.14)
                    } else {
                        field_bg_color(theme)
                    };
                    let text_col = if selected {
                        theme.text_primary
                    } else {
                        theme.text_secondary
                    };
                    let dot_bg = if selected {
                        theme.primary_hover
                    } else {
                        theme.text_muted.opacity(0.3)
                    };

                    div()
                        .id(ElementId::Name(format!("auth-gender-{value}").into()))
                        .w_full()
                        .h(px(CONTROL_HEIGHT_PX))
                        .px(px(16.0))
                        .rounded(px(CONTROL_RADIUS_PX))
                        .border_1()
                        .border_color(border)
                        .bg(bg)
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.auth_gender = value.to_string();
                            cx.notify();
                        }))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(text_col)
                                .child(label),
                        )
                        .child(div().size(px(10.0)).rounded_full().bg(dot_bg))
                })),
        )
        .child(render_primary_cta(
            "auth-register-step2-next-btn",
            umuryango_i18n::t(state.locale, "auth.next_btn"),
            state.is_busy,
            theme,
            cx.listener(|this, _, _, cx| this.handle_register_next_step(cx)),
        ))
}

fn render_register_step_3(
    state: &AppState,
    inputs: &AuthInputs,
    form_gap: f32,
    theme: &SemanticTheme,
    window: &Window,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let submit_label = if state.is_busy {
        umuryango_i18n::t(state.locale, "auth.creating_account")
    } else {
        umuryango_i18n::t(state.locale, "auth.create_account_btn")
    };

    div()
        .id("auth-register-step-3")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(form_gap))
        .child(render_rounded_password_input(
            "auth-register-password",
            &inputs.password,
            state.locale,
            theme,
            window,
            cx,
        ))
        .child(render_rounded_password_input(
            "auth-register-confirm-password",
            &inputs.confirm_password,
            state.locale,
            theme,
            window,
            cx,
        ))
        .child(render_primary_cta(
            "auth-register-submit-btn",
            submit_label,
            state.is_busy,
            theme,
            cx.listener(|this, _, _, cx| this.handle_register_submit(cx)),
        ))
}

fn render_step_progress_bar(
    current_step: u8,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let is_dark = theme.mode == ThemeMode::Dark;
    let inactive: gpui_kit::Hsla = if is_dark {
        rgb(0xffffff).opacity(0.18).into()
    } else {
        theme.border_subtle.opacity(0.95)
    };

    div()
        .w_full()
        .max_w(px(260.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .children((1u8..=3u8).map(|step| {
            let active = step <= current_step;
            let bar_color = if active {
                theme.primary_hover
            } else {
                inactive
            };
            let clickable = step < current_step;

            let mut seg = div()
                .id(ElementId::Name(format!("auth-reg-step-bar-{step}").into()))
                .flex_1()
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(bar_color);
            if clickable {
                seg = seg
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.state.is_busy {
                            this.state.auth_register_step = step;
                            cx.notify();
                        }
                    }));
            }
            seg
        }))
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

fn render_primary_cta(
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

fn render_rw_phone_input(
    id: &'static str,
    state: &Entity<InputState>,
    theme: &SemanticTheme,
    window: &Window,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let is_focused = state.read(cx).focus_handle(cx).is_focused(window);
    let border = field_border_color(theme, is_focused);
    let bg = field_bg_color(theme);
    let divider = divider_stroke(theme);

    div()
        .id(id)
        .w_full()
        .h(px(CONTROL_HEIGHT_PX))
        .rounded(px(CONTROL_RADIUS_PX))
        .border_1()
        .border_color(border)
        .bg(bg)
        .flex()
        .flex_row()
        .items_center()
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .px(px(14.0))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .border_r_1()
                .border_color(divider)
                .child(
                    div()
                        .size(px(22.0))
                        .rounded_full()
                        .overflow_hidden()
                        .flex_shrink_0()
                        .child(locale_flag(Locale::Rw, 22.0)),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text_primary)
                        .child("+250"),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .px(px(14.0))
                .child(Input::new(state).borderless(true).theme(theme)),
        )
}

fn render_rounded_text_input(
    id: &'static str,
    state: &Entity<InputState>,
    theme: &SemanticTheme,
    window: &Window,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let is_focused = state.read(cx).focus_handle(cx).is_focused(window);
    div()
        .id(id)
        .w_full()
        .h(px(CONTROL_HEIGHT_PX))
        .px(px(14.0))
        .rounded(px(CONTROL_RADIUS_PX))
        .border_1()
        .border_color(field_border_color(theme, is_focused))
        .bg(field_bg_color(theme))
        .flex()
        .flex_row()
        .items_center()
        .child(Input::new(state).borderless(true).theme(theme))
}

fn render_rounded_password_input(
    id: &'static str,
    state: &Entity<InputState>,
    locale: Locale,
    theme: &SemanticTheme,
    window: &Window,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let is_focused = state.read(cx).focus_handle(cx).is_focused(window);
    let masked = state.read(cx).presentation().is_masked();
    let toggle_label = if masked {
        umuryango_i18n::t(locale, "auth.show_password")
    } else {
        umuryango_i18n::t(locale, "auth.hide_password")
    };
    let target = state.clone();
    let hover_color = theme.text_primary;

    div()
        .id(id)
        .w_full()
        .h(px(CONTROL_HEIGHT_PX))
        .px(px(14.0))
        .rounded(px(CONTROL_RADIUS_PX))
        .border_1()
        .border_color(field_border_color(theme, is_focused))
        .bg(field_bg_color(theme))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(Input::new(state).borderless(true).theme(theme)),
        )
        .child(
            div()
                .id(ElementId::Name(format!("{id}-toggle-show").into()))
                .px(px(6.0))
                .py(px(4.0))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_muted)
                .cursor_pointer()
                .hover(move |s| s.text_color(hover_color))
                .on_click(move |_, window, cx| {
                    target.update(cx, |input, cx| input.toggle_masked(window, cx));
                    window.refresh();
                })
                .child(toggle_label),
        )
}

fn render_mode_switch_link(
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

fn field_bg_color(theme: &SemanticTheme) -> gpui_kit::Hsla {
    if theme.mode == ThemeMode::Dark {
        theme.bg_surface.opacity(0.88)
    } else {
        theme.bg_surface
    }
}

fn field_border_color(theme: &SemanticTheme, is_focused: bool) -> gpui_kit::Hsla {
    if is_focused {
        theme.primary_hover
    } else if theme.mode == ThemeMode::Dark {
        rgb(0xffffff).opacity(0.14).into()
    } else {
        theme.border_subtle
    }
}

fn divider_stroke(theme: &SemanticTheme) -> gpui_kit::Hsla {
    if theme.mode == ThemeMode::Dark {
        rgb(0xffffff).opacity(0.14).into()
    } else {
        theme.border_subtle
    }
}
