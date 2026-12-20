//! Settings hub screen and subpage router (Main, Profile, Family, Language, Appearance, Notifications, Devices, About).

mod about_view;
mod appearance_view;
mod devices_view;
mod family_setup_card;
mod family_view;
pub mod inputs;
mod language_view;
mod list_view;
mod notifications_view;
mod profile_view;

pub use inputs::SettingsScreenInputs;

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Styled, Window, div, px,
};
use umuryango_i18n::{Locale, t};

use crate::RootView;
use crate::common::{Button, ButtonSize, ButtonVariant};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::hooks::use_mobile::is_mobile;
use crate::safe_area::SafeAreaInsets;
use crate::screens::onboarding_inputs::OnboardingInputs;
use crate::state::{AppState, SettingsSubpage};
use crate::theme::SemanticTheme;
use crate::updater::ui::{UpdateBanner, UpdateBannerPlacement};

pub struct SettingsScreen;

impl SettingsScreen {
    pub fn render(
        id: impl Into<ElementId>,
        state: &AppState,
        sms_capture: &crate::sms_capture::SmsCaptureState,
        inputs: &SettingsScreenInputs,
        onboarding_inputs: &OnboardingInputs,
        theme: &SemanticTheme,
        window: &Window,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let mobile = is_mobile(window);
        let locale = state.locale;
        let title = subpage_title(locale, state.settings_subpage);
        let horizontal_pad = if mobile { 12.0 } else { 24.0 };
        let top_pad = if mobile {
            state.safe_area.top_px()
        } else {
            px(0.0)
        };

        let content: AnyElement = match state.settings_subpage {
            SettingsSubpage::Main => list_view::render(state, theme, cx).into_any_element(),
            SettingsSubpage::Profile => {
                profile_view::render(state, inputs, theme, mobile, cx).into_any_element()
            }
            SettingsSubpage::Family => {
                family_view::render(state, inputs, onboarding_inputs, theme, mobile, cx)
                    .into_any_element()
            }
            SettingsSubpage::Language => language_view::render(state, theme, cx).into_any_element(),
            SettingsSubpage::Appearance => {
                appearance_view::render(state, theme, cx).into_any_element()
            }
            SettingsSubpage::Notifications => {
                notifications_view::render(state, sms_capture, inputs, theme, cx).into_any_element()
            }
            SettingsSubpage::Devices => devices_view::render(state, theme, cx).into_any_element(),
            SettingsSubpage::About => about_view::render(state, theme, cx).into_any_element(),
        };

        let mobile_banner = mobile
            .then(|| {
                UpdateBanner::render(
                    "settings-mobile-update-banner",
                    &state.updater.status,
                    locale,
                    theme,
                    UpdateBannerPlacement::new(state.safe_area, false, 720.0),
                    window,
                    cx,
                )
            })
            .flatten();

        div()
            .id(id)
            .flex_1()
            .w_full()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.bg_canvas)
            .font_family(theme.font_family)
            .child(render_sticky_header(
                title,
                top_pad,
                state.safe_area,
                mobile,
                theme,
                cx,
            ))
            .children(mobile_banner)
            .child(
                div()
                    .id("settings-scroll-body")
                    .flex_1()
                    .w_full()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pt(px(12.0))
                    .pb(px(28.0) + state.safe_area.total_bottom_px())
                    .pl(px(horizontal_pad) + state.safe_area.left_px())
                    .pr(px(horizontal_pad) + state.safe_area.right_px())
                    .child(
                        div()
                            .w_full()
                            .max_w(px(720.0))
                            .mx_auto()
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(content),
                    ),
            )
    }
}

fn subpage_title(locale: Locale, subpage: SettingsSubpage) -> String {
    match subpage {
        SettingsSubpage::Main => t(locale, "settings.title"),
        SettingsSubpage::Profile => t(locale, "settings.profile_title"),
        SettingsSubpage::Family => t(locale, "settings.family_title"),
        SettingsSubpage::Language => t(locale, "settings.language_short"),
        SettingsSubpage::Appearance => t(locale, "settings.appearance_title"),
        SettingsSubpage::Notifications => t(locale, "notifications.title"),
        SettingsSubpage::Devices => t(locale, "settings.devices_title"),
        SettingsSubpage::About => t(locale, "settings.about_app"),
    }
}

fn render_sticky_header(
    title: String,
    top_pad: gpui_kit::Pixels,
    safe_area: SafeAreaInsets,
    mobile: bool,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let horizontal = if mobile { 12.0 } else { 24.0 };
    div()
        .id("settings-header")
        .w_full()
        .flex_shrink_0()
        .pt(top_pad)
        .pl(px(horizontal) + safe_area.left_px())
        .pr(px(horizontal) + safe_area.right_px())
        .bg(theme.bg_canvas)
        .border_b_1()
        .border_color(theme.border_subtle.opacity(0.45))
        .child(
            div()
                .w_full()
                .max_w(px(720.0))
                .mx_auto()
                .h(px(56.0))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(
                    Button::new("settings-back-btn")
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::IconSm)
                        .theme(theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.settings_go_back(cx);
                        }))
                        .child(app_icon(
                            AppIcon::ArrowLeft,
                            IconSize::Md,
                            IconTone::Default,
                            theme,
                        )),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_lg()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_primary)
                        .child(title),
                ),
        )
}

pub(super) fn settings_section_label(title: String, theme: &SemanticTheme) -> impl IntoElement {
    div()
        .px(px(14.0))
        .pt(px(12.0))
        .pb(px(4.0))
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.text_muted)
        .child(title)
}

pub(super) fn settings_list_row(
    id: impl Into<ElementId>,
    icon: AppIcon,
    title: String,
    subtitle: Option<String>,
    right_value: Option<String>,
    theme: &SemanticTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    settings_list_row_with_leading(
        id,
        app_icon(icon, IconSize::Md, IconTone::Muted, theme).into_any_element(),
        title,
        subtitle,
        right_value,
        theme,
        on_click,
    )
}

pub(super) fn settings_list_row_with_leading(
    id: impl Into<ElementId>,
    leading: AnyElement,
    title: String,
    subtitle: Option<String>,
    right_value: Option<String>,
    theme: &SemanticTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let hover_bg = theme.bg_surface;

    div()
        .id(id)
        .w_full()
        .min_h(px(54.0))
        .px(px(14.0))
        .py(px(10.0))
        .rounded(theme.radius_lg())
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .on_click(on_click)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(14.0))
                .child(
                    div()
                        .w(px(24.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .child(leading),
                )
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
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_primary)
                                .truncate()
                                .child(title),
                        )
                        .children(subtitle.map(|sub| {
                            div()
                                .text_xs()
                                .text_color(theme.text_muted)
                                .truncate()
                                .child(sub)
                        })),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .children(
                    right_value.map(|val| div().text_xs().text_color(theme.text_muted).child(val)),
                )
                .child(app_icon(
                    AppIcon::ChevronRight,
                    IconSize::Sm,
                    IconTone::Muted,
                    theme,
                )),
        )
}
