//! Devices subpage: list active device sessions and revoke other devices.

use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, IntoElement, ParentElement, Styled, div, px};
use umuryango_i18n::t;

use crate::RootView;
use crate::common::{
    Badge, Button, ButtonSize, Card, CardAction, CardContent, CardHeader, CardSize, CardTitle,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::state::AppState;
use crate::theme::SemanticTheme;

pub(super) fn render(
    state: &AppState,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = state.locale;
    let busy = state.is_busy;

    div().id("settings-devices-view").w_full().child(
        Card::new()
            .size(CardSize::Sm)
            .gap(px(12.0))
            .py(px(16.0))
            .border_1()
            .border_color(theme.border_subtle)
            .theme(theme)
            .child(
                CardHeader::new()
                    .size(CardSize::Sm)
                    .action(
                        CardAction::new().child(
                            Button::new("settings-refresh-devices-btn")
                                .outline()
                                .size(ButtonSize::Xs)
                                .icon_start(AppIcon::SyncPending)
                                .label(t(loc, "common.refresh"))
                                .disabled(busy)
                                .theme(theme)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.refresh_devices(cx);
                                })),
                        ),
                    )
                    .theme(theme)
                    .child(
                        CardTitle::new(t(loc, "settings.devices_title"))
                            .text_base()
                            .theme(theme),
                    ),
            )
            .child(
                CardContent::new()
                    .size(CardSize::Sm)
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .children(if state.user_devices.is_empty() {
                        vec![
                            div()
                                .text_xs()
                                .text_color(theme.text_muted)
                                .child(t(loc, "settings.no_devices"))
                                .into_any_element(),
                        ]
                    } else {
                        state
                            .user_devices
                            .iter()
                            .map(|dev| {
                                let dev_id = dev.id;
                                let last_seen =
                                    dev.last_seen_at.format("%Y-%m-%d %H:%M").to_string();
                                let meta = format!(
                                    "{} · v{} · {}",
                                    dev.platform, dev.app_version, last_seen
                                );
                                div()
                                    .id(format!("settings-device-row-{dev_id}"))
                                    .w_full()
                                    .p(px(12.0))
                                    .rounded(theme.radius_lg())
                                    .bg(theme.bg_canvas)
                                    .border_1()
                                    .border_color(if dev.is_current {
                                        theme.accent_primary.opacity(0.65)
                                    } else {
                                        theme.border_subtle.opacity(0.65)
                                    })
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(12.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(12.0))
                                            .child(app_icon(
                                                AppIcon::Device,
                                                IconSize::Md,
                                                if dev.is_current {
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
                                                            .truncate()
                                                            .child(dev.device_name.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(theme.text_muted)
                                                            .truncate()
                                                            .child(meta),
                                                    ),
                                            ),
                                    )
                                    .child(if dev.is_current {
                                        Badge::new(t(loc, "settings.this_device"))
                                            .secondary()
                                            .theme(theme)
                                            .into_any_element()
                                    } else {
                                        Button::new(format!("settings-revoke-device-{dev_id}"))
                                            .destructive()
                                            .size(ButtonSize::Xs)
                                            .label(t(loc, "settings.revoke_device"))
                                            .disabled(busy)
                                            .theme(theme)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.revoke_device(dev_id, cx);
                                            }))
                                            .into_any_element()
                                    })
                                    .into_any_element()
                            })
                            .collect()
                    }),
            ),
    )
}
