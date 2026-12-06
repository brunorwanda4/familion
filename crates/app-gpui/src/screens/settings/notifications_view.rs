//! Notifications subpage: persistent toggle switches, OS permission banner, and recent alerts.

use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, IntoElement, ParentElement, Styled, div, px};
use umuryango_i18n::t;

use crate::RootView;
use crate::common::{
    Button, ButtonSize, Card, CardAction, CardContent, CardHeader, CardSize, CardTitle, Switch,
};
use crate::components::notification_row::NotificationRow;
use crate::state::{AppState, Screen};
use crate::theme::SemanticTheme;

pub(super) fn render(
    state: &AppState,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = state.locale;
    let prefs = state.notification_prefs;
    let toggles = [
        (
            "phone_notifications_enabled",
            "settings-notif-phone",
            prefs.phone_notifications_enabled,
            t(loc, "notifications_settings.enable_phone_notifications"),
            t(
                loc,
                "notifications_settings.enable_phone_notifications_desc",
            ),
        ),
        (
            "transaction_alerts",
            "settings-notif-tx",
            prefs.transaction_alerts,
            t(loc, "notifications_settings.family_activity_alerts"),
            t(loc, "notifications_settings.family_activity_alerts_desc"),
        ),
        (
            "reminders_enabled",
            "settings-notif-reminders",
            prefs.reminders_enabled,
            t(loc, "notifications_settings.upcoming_reminders"),
            t(loc, "notifications_settings.upcoming_reminders_desc"),
        ),
        (
            "hide_balances_on_lock_screen",
            "settings-notif-hide-balances",
            prefs.hide_balances_on_lock_screen,
            t(loc, "notifications_settings.hide_balances_on_lock_screen"),
            t(
                loc,
                "notifications_settings.hide_balances_on_lock_screen_desc",
            ),
        ),
        (
            "update_alerts",
            "settings-notif-updates",
            prefs.update_alerts,
            t(loc, "settings.notif_updates"),
            t(loc, "settings.notif_updates_desc"),
        ),
        (
            "sound_enabled",
            "settings-notif-sound",
            prefs.sound_enabled,
            t(loc, "settings.notif_sound"),
            t(loc, "settings.notif_sound_desc"),
        ),
    ];

    div()
        .id("settings-notifications-view")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
            Card::new()
                .size(CardSize::Sm)
                .gap(px(10.0))
                .py(px(16.0))
                .border_1()
                .border_color(theme.border_subtle)
                .theme(theme)
                .child(
                    CardHeader::new().size(CardSize::Sm).theme(theme).child(
                        CardTitle::new(t(loc, "notifications_settings.title"))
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
                        .children((!state.android_notifications_permitted).then(|| {
                            div()
                                .id("settings-notif-permission-banner")
                                .w_full()
                                .p(px(12.0))
                                .rounded(theme.radius_lg())
                                .bg(theme.warning_color.opacity(0.10))
                                .border_1()
                                .border_color(theme.warning_color.opacity(0.45))
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .child(div().text_xs().text_color(theme.text_primary).child(t(
                                    loc,
                                    "notifications_settings.permission_required_banner",
                                )))
                                .child(
                                    div().flex().flex_row().justify_end().child(
                                        Button::new("settings-notif-request-permission")
                                            .size(ButtonSize::Xs)
                                            .label(t(
                                                loc,
                                                "notifications_settings.enable_phone_notifications",
                                            ))
                                            .theme(theme)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.request_android_notification_permission(cx);
                                            })),
                                    ),
                                )
                        }))
                        .children(toggles.into_iter().map(
                            |(key, switch_id, checked, title, desc)| {
                                div()
                                    .w_full()
                                    .p(px(12.0))
                                    .rounded(theme.radius_lg())
                                    .bg(theme.bg_canvas)
                                    .border_1()
                                    .border_color(theme.border_subtle.opacity(0.65))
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
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.text_primary)
                                                    .child(title),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.text_muted)
                                                    .child(desc),
                                            ),
                                    )
                                    .child(
                                        Switch::new(switch_id)
                                            .checked(checked)
                                            .theme(theme)
                                            .on_change(cx.listener(move |this, next, _, cx| {
                                                this.toggle_notification_pref(key, *next, cx);
                                            })),
                                    )
                            },
                        )),
                ),
        )
        .child(
            Card::new()
                .size(CardSize::Sm)
                .gap(px(10.0))
                .py(px(16.0))
                .border_1()
                .border_color(theme.border_subtle)
                .theme(theme)
                .child(
                    CardHeader::new()
                        .size(CardSize::Sm)
                        .action(
                            CardAction::new().child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        Button::new("settings-notif-open-page")
                                            .ghost()
                                            .size(ButtonSize::Xs)
                                            .label(t(loc, "dashboard.view_all"))
                                            .theme(theme)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.select_screen(Screen::Notifications, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("settings-notif-mark-read")
                                            .outline()
                                            .size(ButtonSize::Xs)
                                            .label(t(loc, "notifications.mark_all_read"))
                                            .disabled(state.unread_notifications_count == 0)
                                            .theme(theme)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.mark_all_notifications_read(cx);
                                            })),
                                    ),
                            ),
                        )
                        .theme(theme)
                        .child(
                            CardTitle::new(t(loc, "notifications.title"))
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
                        .children(if state.notifications.is_empty() {
                            vec![
                                div()
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .child(t(loc, "notifications.empty"))
                                    .into_any_element(),
                            ]
                        } else {
                            state
                                .notifications
                                .iter()
                                .take(8)
                                .map(|item| {
                                    NotificationRow::render(
                                        format!("settings-notif-row-{}", item.id),
                                        item,
                                        state,
                                        true,
                                        theme,
                                        cx,
                                    )
                                    .into_any_element()
                                })
                                .collect()
                        }),
                ),
        )
}
