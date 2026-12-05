//! 3-step `CREATE ACCOUNT` registration flow with directional slide+fade transitions,
//! rounded `FloatingInput` fields, `PhoneInput`, Day/Month/Year `Select`s, and `RadioGroup`.

use std::time::Duration;

use chrono::{Datelike, Utc};
use gpui_kit::prelude::*;
use gpui_kit::{
    Animation, AnimationExt as _, Context, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, SharedString, Styled, div, ease_out_quint, px,
};
use umuryango_core_domain::models::FamilyRelationship;
use umuryango_i18n::{Translator, terms};

use super::auth::AuthResponsiveLayout;
use super::auth_inputs::AuthInputs;
use super::auth_views::{
    CONTROL_HEIGHT_PX, CONTROL_RADIUS_PX, field_bg_color, field_border_color,
    render_back_square_button, render_floating_password_input, render_floating_text_input,
    render_mode_switch_link, render_primary_cta,
};
use crate::RootView;
use crate::actions_auth_oauth::days_in_month;
use crate::common::{
    Avatar, AvatarSize, Checkbox, Label, PhoneInput, RadioGroupContainer, RadioGroupItem, Select,
    SelectItem,
};
use crate::state::{AppState, AuthViewMode};
use crate::theme::{SemanticTheme, ThemeMode};

pub(crate) fn render_register_view(
    state: &AppState,
    inputs: &AuthInputs,
    layout: AuthResponsiveLayout,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let step = state.auth_register_step.clamp(1, 3);
    let title = Translator::t(state.locale, terms::REGISTER_TITLE, None).to_uppercase();
    let _step_caption = umuryango_i18n::t_args(
        state.locale,
        "auth.step_of",
        &[("step", &step.to_string()), ("total", "3")],
    );
    let step_desc_key = match step {
        1 => "auth.register_step1_desc",
        2 => "auth.register_step2_desc",
        _ => "auth.register_step3_desc",
    };
    let step_description = umuryango_i18n::t(state.locale, step_desc_key);

    let step_body = match step {
        1 => render_register_step_1(state, inputs, layout.form_gap, theme, cx).into_any_element(),
        2 => render_register_step_2(state, layout.form_gap, theme, cx).into_any_element(),
        _ => render_register_step_3(state, inputs, layout.form_gap, theme, cx).into_any_element(),
    };

    let dir = if state.auth_step_direction < 0 {
        -1.0
    } else {
        1.0
    };
    let anim_id = ElementId::Name(
        format!(
            "auth-reg-step-anim-{}-{}",
            step, state.auth_step_transition_id
        )
        .into(),
    );
    let animated_step_body = div().w_full().child(step_body).with_animation(
        anim_id,
        Animation::new(Duration::from_millis(240)).with_easing(ease_out_quint()),
        move |el, delta| {
            let shift = (1.0 - delta) * 28.0 * dir;
            el.ml(px(shift)).mr(px(-shift)).opacity(delta)
        },
    );

    div()
        .id("auth-register-view")
        .w_full()
        .max_w(px(360.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(layout.section_gap))
        // CREATE ACCOUNT + 3-segment progress bar + small description
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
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
                        .w_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(3.0))
                        // .child(
                        //     div()
                        //         .text_xs()
                        //         .font_weight(FontWeight::MEDIUM)
                        //         .text_color(theme.text_secondary)
                        //         .child(step_caption),
                        // )
                        .child(
                            div()
                                .w_full()
                                .max_w(px(300.0))
                                .text_center()
                                .text_xs()
                                .text_color(theme.text_muted)
                                .child(step_description),
                        ),
                ),
        )
        .child(animated_step_body)
}

fn render_register_step_1(
    state: &AppState,
    inputs: &AuthInputs,
    form_gap: f32,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let google_chip = (state.auth_google_signup_token.is_some()
        && (state.auth_google_email.is_some() || state.auth_google_avatar_url.is_some()))
    .then(|| {
        let email_label = state
            .auth_google_email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&state.auth_full_name)
            .to_string();
        div()
            .id("auth-register-google-profile")
            .w_full()
            .px(px(12.0))
            .py(px(8.0))
            .rounded(px(CONTROL_RADIUS_PX))
            .bg(field_bg_color(theme))
            .border_1()
            .border_color(field_border_color(theme, false))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.0))
            .child(Avatar::from_profile(
                &state.auth_full_name,
                state.auth_google_avatar_url.as_deref(),
                AvatarSize::Sm,
                theme,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text_secondary)
                    .truncate()
                    .child(email_label),
            )
    });

    div()
        .id("auth-register-step-1")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(form_gap))
        .children(google_chip)
        .child(render_floating_text_input(
            "auth-register-full-name",
            umuryango_i18n::t(state.locale, "auth.full_name"),
            &inputs.full_name,
            state.is_busy,
            theme,
        ))
        .child(
            PhoneInput::new("auth-register-phone", &inputs.phone)
                .disabled(state.is_busy)
                .theme(theme),
        )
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
                        .label(umuryango_i18n::t(state.locale, "legal.consent_checkbox"))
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
                            this.open_terms_screen(cx);
                        }))
                        .child(umuryango_i18n::t(state.locale, "legal.read_terms")),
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
    let locale = state.locale;
    let current_year = Utc::now().year();
    let max_year = current_year - 13;
    let min_year = current_year - 120;

    let effective_year = state.auth_birth_year.unwrap_or(2000);
    let effective_month = state.auth_birth_month.unwrap_or(1);
    let max_days = days_in_month(effective_year, effective_month);

    let border_col = field_border_color(theme, false);
    let bg_col = field_bg_color(theme);

    let mut day_select = Select::new("auth-dob-day-select")
        .flex_1()
        .min_w_0()
        .outlined(true)
        .radius(px(CONTROL_RADIUS_PX))
        .height_px(CONTROL_HEIGHT_PX)
        .trigger_bg(bg_col)
        .border_color(border_col)
        .focus_border_color(theme.primary_hover)
        .max_content_height(220.0)
        .disabled(state.is_busy)
        .placeholder(umuryango_i18n::t(locale, "auth.dob_day"))
        .theme(theme)
        .items((1u32..=max_days).map(|d| {
            let s = d.to_string();
            SelectItem::new(
                ElementId::Name(format!("auth-dob-day-{d}").into()),
                s.clone(),
                s,
            )
        }))
        .on_value_change(cx.listener(|this, val: &SharedString, _, cx| {
            this.state.auth_birth_day = val.parse::<u32>().ok();
            cx.notify();
        }));
    if let Some(d) = state.auth_birth_day {
        day_select = day_select.value(d.to_string());
    }

    let mut month_select = Select::new("auth-dob-month-select")
        .flex_1()
        .min_w_0()
        .outlined(true)
        .radius(px(CONTROL_RADIUS_PX))
        .height_px(CONTROL_HEIGHT_PX)
        .trigger_bg(bg_col)
        .border_color(border_col)
        .focus_border_color(theme.primary_hover)
        .max_content_height(220.0)
        .disabled(state.is_busy)
        .placeholder(umuryango_i18n::t(locale, "auth.dob_month"))
        .theme(theme)
        .items((1u32..=12u32).map(|m| {
            let label = umuryango_i18n::t(locale, &format!("auth.month_{m}"));
            SelectItem::new(
                ElementId::Name(format!("auth-dob-month-{m}").into()),
                m.to_string(),
                label,
            )
        }))
        .on_value_change(cx.listener(|this, val: &SharedString, _, cx| {
            if let Ok(m) = val.parse::<u32>() {
                this.state.auth_birth_month = Some(m);
                if let Some(day) = this.state.auth_birth_day {
                    let y = this.state.auth_birth_year.unwrap_or(2000);
                    let max_d = days_in_month(y, m);
                    if day > max_d {
                        this.state.auth_birth_day = Some(max_d);
                    }
                }
                cx.notify();
            }
        }));
    if let Some(m) = state.auth_birth_month {
        month_select = month_select.value(m.to_string());
    }

    let mut year_select = Select::new("auth-dob-year-select")
        .flex_1()
        .min_w_0()
        .outlined(true)
        .radius(px(CONTROL_RADIUS_PX))
        .height_px(CONTROL_HEIGHT_PX)
        .trigger_bg(bg_col)
        .border_color(border_col)
        .focus_border_color(theme.primary_hover)
        .max_content_height(220.0)
        .disabled(state.is_busy)
        .placeholder(umuryango_i18n::t(locale, "auth.dob_year"))
        .theme(theme)
        .items((min_year..=max_year).rev().map(|y| {
            let s = y.to_string();
            SelectItem::new(
                ElementId::Name(format!("auth-dob-year-{y}").into()),
                s.clone(),
                s,
            )
        }))
        .on_value_change(cx.listener(|this, val: &SharedString, _, cx| {
            if let Ok(y) = val.parse::<i32>() {
                this.state.auth_birth_year = Some(y);
                if let (Some(day), Some(m)) =
                    (this.state.auth_birth_day, this.state.auth_birth_month)
                {
                    let max_d = days_in_month(y, m);
                    if day > max_d {
                        this.state.auth_birth_day = Some(max_d);
                    }
                }
                cx.notify();
            }
        }));
    if let Some(y) = state.auth_birth_year {
        year_select = year_select.value(y.to_string());
    }

    let selected_gender_idx = match FamilyRelationship::normalize_gender(&state.auth_gender) {
        "FEMALE" => Some(1),
        "MALE" => Some(0),
        _ => None,
    };

    div()
        .id("auth-register-step-2")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(form_gap + 4.0))
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(Label::new(umuryango_i18n::t(locale, "auth.age_label")).theme(theme))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(day_select)
                        .child(month_select)
                        .child(year_select),
                ),
        )
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(Label::new(Translator::t(locale, terms::GENDER, None)).theme(theme))
                .child(
                    RadioGroupContainer::horizontal("auth-register-gender-group")
                        .selected_index(selected_gender_idx)
                        .gap(px(32.0))
                        .disabled(state.is_busy)
                        .theme(theme)
                        .item(
                            RadioGroupItem::new("auth-gender-male")
                                .primary_accent(true)
                                .label(Translator::t(locale, terms::GENDER_MALE, None)),
                        )
                        .item(
                            RadioGroupItem::new("auth-gender-female")
                                .primary_accent(true)
                                .label(Translator::t(locale, terms::GENDER_FEMALE, None)),
                        )
                        .on_change(cx.listener(|this, idx: &usize, _, cx| {
                            this.state.auth_gender = if *idx == 1 {
                                "FEMALE".to_string()
                            } else {
                                "MALE".to_string()
                            };
                            cx.notify();
                        })),
                ),
        )
        .child(
            div()
                .w_full()
                .pt(px(4.0))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(render_back_square_button(
                    "auth-register-step2-back-btn",
                    state.is_busy,
                    theme,
                    cx.listener(|this, _, _, cx| this.handle_auth_back(cx)),
                ))
                .child(div().flex_1().min_w_0().child(render_primary_cta(
                    "auth-register-step2-next-btn",
                    umuryango_i18n::t(locale, "auth.next_btn"),
                    state.is_busy,
                    theme,
                    cx.listener(|this, _, _, cx| this.handle_register_next_step(cx)),
                ))),
        )
}

fn render_register_step_3(
    state: &AppState,
    inputs: &AuthInputs,
    form_gap: f32,
    theme: &SemanticTheme,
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
        .child(render_floating_password_input(
            "auth-register-password",
            umuryango_i18n::t(state.locale, "auth.password"),
            &inputs.password,
            state.is_busy,
            state.locale,
            theme,
            cx,
        ))
        .child(render_floating_password_input(
            "auth-register-confirm-password",
            umuryango_i18n::t(state.locale, "auth.confirm_password"),
            &inputs.confirm_password,
            state.is_busy,
            state.locale,
            theme,
            cx,
        ))
        .child(
            div()
                .w_full()
                .pt(px(4.0))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(render_back_square_button(
                    "auth-register-step3-back-btn",
                    state.is_busy,
                    theme,
                    cx.listener(|this, _, _, cx| this.handle_auth_back(cx)),
                ))
                .child(div().flex_1().min_w_0().child(render_primary_cta(
                    "auth-register-submit-btn",
                    submit_label,
                    state.is_busy,
                    theme,
                    cx.listener(|this, _, _, cx| this.handle_register_submit(cx)),
                ))),
        )
}

fn render_step_progress_bar(
    current_step: u8,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let is_dark = theme.mode == ThemeMode::Dark;
    let inactive: gpui_kit::Hsla = if is_dark {
        theme.text_primary.opacity(0.18)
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
                        this.go_to_register_step(step, cx);
                    }));
            }
            seg
        }))
}
