//! Profile settings subpage: avatar, name, age stepper, gender, phone, and Google-only email linking.

use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, IntoElement, ParentElement, Styled, div, px};
use umuryango_i18n::t;

use super::inputs::SettingsScreenInputs;
use crate::RootView;
use crate::assets::AppAssets;
use crate::common::{
    Avatar, AvatarSize, Badge, Button, ButtonSize, Card, CardContent, CardHeader, CardSize,
    CardTitle, Input, InputContentType, Label, Spinner,
};
use crate::components::icon::{AppIcon, IconSize, IconTone};
use crate::state::AppState;
use crate::theme::SemanticTheme;

pub(super) fn render(
    state: &AppState,
    inputs: &SettingsScreenInputs,
    theme: &SemanticTheme,
    mobile: bool,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = state.locale;
    let busy = state.is_busy;
    let link_pending = state.settings_profile_google_link_pending;
    let current_email = state
        .user_email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let avatar_block = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(12.0))
                .min_w_0()
                .child(Avatar::from_profile(
                    &state.user_name,
                    state.user_avatar_url.as_deref(),
                    AvatarSize::Lg,
                    theme,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .min_w_0()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .truncate()
                                .child(if state.user_name.trim().is_empty() {
                                    t(loc, "settings.profile_title")
                                } else {
                                    state.user_name.clone()
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_muted)
                                .truncate()
                                .child(state.user_phone.clone()),
                        ),
                ),
        )
        .child(
            Button::new("settings-regen-avatar-btn")
                .outline()
                .size(ButtonSize::Sm)
                .icon_start(AppIcon::SyncPending)
                .label(t(loc, "settings.regenerate_avatar"))
                .disabled(busy)
                .theme(theme)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.regenerate_profile_avatar(cx);
                })),
        );

    let age_row = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(Label::new(t(loc, "settings.age_label")).theme(theme))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    Button::new("settings-age-dec-btn")
                        .outline()
                        .size(ButtonSize::IconSm)
                        .icon_start(AppIcon::Minus)
                        .disabled(busy)
                        .theme(theme)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.adjust_profile_age(-1, window, cx);
                        })),
                )
                .child(
                    div().flex_1().child(
                        Input::new(&inputs.profile_age)
                            .id("settings-profile-age-input")
                            .disabled(busy)
                            .theme(theme),
                    ),
                )
                .child(
                    Button::new("settings-age-inc-btn")
                        .outline()
                        .size(ButtonSize::IconSm)
                        .icon_start(AppIcon::Add)
                        .disabled(busy)
                        .theme(theme)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.adjust_profile_age(1, window, cx);
                        })),
                ),
        );

    let gender_options = [
        ("MALE", "auth.gender_male"),
        ("FEMALE", "auth.gender_female"),
        ("OTHER", "auth.gender_other"),
    ];
    let gender_row = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(Label::new(t(loc, "auth.gender")).theme(theme))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(8.0))
                .children(gender_options.into_iter().map(|(code, key)| {
                    let active = state.settings_profile_gender_draft == code;
                    let mut btn = Button::new(format!("settings-gender-{code}"))
                        .size(ButtonSize::Sm)
                        .flex_1()
                        .label(t(loc, key))
                        .disabled(busy)
                        .theme(theme)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_profile_gender(code, cx);
                        }));
                    if !active {
                        btn = btn.outline();
                    }
                    btn
                })),
        );

    let age_gender_section = if mobile {
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(age_row)
            .child(gender_row)
    } else {
        div()
            .flex()
            .flex_row()
            .items_end()
            .gap(px(16.0))
            .child(div().w(px(190.0)).child(age_row))
            .child(div().flex_1().child(gender_row))
    };

    let google_btn_label = if link_pending {
        t(loc, "auth.google_auth_opening")
    } else if current_email.is_some() {
        t(loc, "settings.change_google_email")
    } else {
        t(loc, "settings.link_with_google")
    };

    let hover_bg = theme.bg_canvas;
    let mut google_btn = div()
        .id("settings-google-email-btn")
        .w_full()
        .h(px(44.0))
        .px(px(14.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(theme.border_subtle)
        .bg(theme.bg_canvas)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.text_primary);

    if busy || link_pending {
        google_btn = google_btn.opacity(0.65).child(
            Spinner::new()
                .size(IconSize::Sm)
                .tone(IconTone::Default)
                .theme(theme),
        );
    } else {
        google_btn = google_btn
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg.opacity(0.75)))
            .child(
                gpui_kit::img(AppAssets::GOOGLE_G_PATH)
                    .w(px(18.0))
                    .h(px(18.0))
                    .flex_shrink_0(),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.start_google_email_link(cx);
            }));
    }
    google_btn = google_btn.child(google_btn_label);

    div()
        .id("settings-profile-view")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        // Card 1: Personal Details
        .child(
            Card::new()
                .size(CardSize::Sm)
                .gap(px(14.0))
                .py(px(18.0))
                .border_1()
                .border_color(theme.border_subtle)
                .theme(theme)
                .child(
                    CardHeader::new().size(CardSize::Sm).theme(theme).child(
                        CardTitle::new(t(loc, "settings.profile_title"))
                            .text_base()
                            .theme(theme),
                    ),
                )
                .child(
                    CardContent::new()
                        .size(CardSize::Sm)
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .child(avatar_block)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(Label::new(t(loc, "auth.full_name")).theme(theme))
                                .child(
                                    Input::new(&inputs.profile_name)
                                        .id("settings-profile-name-input")
                                        .disabled(busy)
                                        .theme(theme),
                                ),
                        )
                        .child(age_gender_section)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(Label::new(t(loc, "auth.phone_number")).theme(theme))
                                .child(
                                    Input::new(&inputs.profile_phone)
                                        .id("settings-profile-phone-input")
                                        .content_type(InputContentType::TelephoneNumber)
                                        .disabled(busy)
                                        .theme(theme),
                                ),
                        )
                        .child(
                            div().pt(px(4.0)).child(
                                Button::new("settings-profile-save-btn")
                                    .w_full()
                                    .icon_start(AppIcon::Check)
                                    .label(t(loc, "settings.save_profile"))
                                    .loading(busy)
                                    .disabled(busy)
                                    .theme(theme)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save_profile_settings(cx);
                                    })),
                            ),
                        ),
                ),
        )
        // Card 2: Google-Verified Email
        .child(
            Card::new()
                .size(CardSize::Sm)
                .gap(px(12.0))
                .py(px(18.0))
                .border_1()
                .border_color(theme.border_subtle)
                .theme(theme)
                .child(
                    CardHeader::new().size(CardSize::Sm).theme(theme).child(
                        CardTitle::new(t(loc, "settings.email_google_title"))
                            .text_base()
                            .theme(theme),
                    ),
                )
                .child(
                    CardContent::new()
                        .size(CardSize::Sm)
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .p(px(12.0))
                                .rounded(px(8.0))
                                .bg(theme.bg_canvas)
                                .border_1()
                                .border_color(theme.border_subtle.opacity(0.7))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if current_email.is_some() {
                                            theme.text_primary
                                        } else {
                                            theme.text_muted
                                        })
                                        .truncate()
                                        .child(
                                            current_email.map(ToOwned::to_owned).unwrap_or_else(
                                                || t(loc, "settings.no_email_linked"),
                                            ),
                                        ),
                                )
                                .children(current_email.map(|_| {
                                    Badge::new(t(loc, "settings.google_verified"))
                                        .secondary()
                                        .theme(theme)
                                })),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_muted)
                                .child(t(loc, "settings.email_google_only_hint")),
                        )
                        .child(google_btn),
                ),
        )
}
