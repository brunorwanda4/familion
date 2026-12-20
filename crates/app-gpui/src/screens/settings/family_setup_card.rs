//! Inline Create or Join Family card rendered inside Settings -> Family.

use gpui_kit::prelude::*;
use gpui_kit::{Context, IntoElement, ParentElement, Styled, div, px};
use umuryango_i18n::{Translator, t, terms};

use crate::RootView;
use crate::common::{
    Button, ButtonSize, ButtonVariant, Card, CardContent, CardHeader, CardSize, CardTitle, InputOTP,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::components::money::SegmentedTabBar;
use crate::screens::auth_views::render_floating_text_input;
use crate::screens::onboarding::OnboardingScreen;
use crate::screens::onboarding_inputs::OnboardingInputs;
use crate::state::AppState;
use crate::theme::SemanticTheme;

pub(super) fn render(
    state: &AppState,
    onboarding_inputs: &OnboardingInputs,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = state.locale;
    let busy = state.is_busy;
    let active_tab = state.settings_family_setup_tab.min(1);
    let tab_labels = [
        Translator::t(loc, terms::CREATE_FAMILY, None),
        Translator::t(loc, terms::JOIN_FAMILY, None),
    ];

    let mut header = CardHeader::new().size(CardSize::Sm).theme(theme).child(
        CardTitle::new(t(loc, "members.setup_family_btn"))
            .text_base()
            .theme(theme),
    );
    if !state.families.is_empty() {
        header = header.action(
            Button::new("settings-family-setup-close-btn")
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::IconSm)
                .theme(theme)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_settings_family_setup_open(false, cx);
                }))
                .child(app_icon(
                    AppIcon::Close,
                    IconSize::Sm,
                    IconTone::Muted,
                    theme,
                )),
        );
    }

    let tab_body = if active_tab == 0 {
        let submit_label = if busy {
            t(loc, "onboarding.creating_family")
        } else {
            t(loc, "onboarding.create_btn")
        };

        div()
            .id("settings-family-setup-create-panel")
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_muted)
                    .child(t(loc, "onboarding.create_family_desc")),
            )
            .child(
                render_floating_text_input(
                    "settings-create-family-name-input",
                    Translator::t(loc, terms::FAMILY_NAME, None),
                    &onboarding_inputs.family_name,
                    busy,
                    theme,
                )
                .on_surface()
                .label_bg(theme.bg_surface),
            )
            .child(OnboardingScreen::render_role_select(
                "settings-create-role",
                state,
                theme,
                cx,
            ))
            .child(
                Button::new("settings-create-family-submit-btn")
                    .w_full()
                    .icon_start(AppIcon::Add)
                    .label(submit_label)
                    .loading(busy)
                    .disabled(busy)
                    .theme(theme)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_create_family_submit(cx);
                    })),
            )
            .into_any_element()
    } else {
        let submit_label = if busy {
            t(loc, "onboarding.sending_request")
        } else {
            t(loc, "onboarding.request_join_btn")
        };

        div()
            .id("settings-family-setup-join-panel")
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_muted)
                    .text_center()
                    .child(Translator::t(loc, terms::ENTER_4_CHAR_CODE, None)),
            )
            .child(
                div().w_full().flex().justify_center().child(
                    InputOTP::new(&onboarding_inputs.join_code)
                        .groups(1)
                        .boxed(true)
                        .uppercase_alphanumeric(true)
                        .disabled(busy)
                        .theme(theme)
                        .on_change(cx.listener(|this, code: &String, _, cx| {
                            this.state.onboarding_join_code = code.clone();
                            cx.notify();
                        }))
                        .on_submit(cx.listener(|this, code: &String, _, cx| {
                            this.state.onboarding_join_code = code.clone();
                            this.handle_join_family_submit(cx);
                        })),
                ),
            )
            .child(OnboardingScreen::render_role_select(
                "settings-join-role",
                state,
                theme,
                cx,
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_muted)
                    .text_center()
                    .child(t(loc, "onboarding.join_request_hint")),
            )
            .child(
                Button::new("settings-join-family-submit-btn")
                    .w_full()
                    .icon_start(AppIcon::Check)
                    .label(submit_label)
                    .loading(busy)
                    .disabled(busy)
                    .theme(theme)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_join_family_submit(cx);
                    })),
            )
            .into_any_element()
    };

    Card::new()
        .size(CardSize::Sm)
        .gap(px(12.0))
        .py(px(16.0))
        .border_1()
        .border_color(theme.border_subtle)
        .theme(theme)
        .child(header)
        .child(
            CardContent::new()
                .size(CardSize::Sm)
                .flex()
                .flex_col()
                .gap(px(12.0))
                .children(state.families.is_empty().then(|| {
                    div()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child(t(loc, "members.no_family_selected"))
                }))
                .child(SegmentedTabBar::render(
                    "settings-family-setup-tabs",
                    &tab_labels,
                    active_tab,
                    theme,
                    cx,
                    |idx, this, window, cx| {
                        this.set_settings_family_setup_tab(idx, window, cx);
                    },
                ))
                .child(tab_body),
        )
}
