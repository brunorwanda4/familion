//! Notifications subpage: persistent toggle switches and recent activity alerts.

use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, IntoElement, ParentElement, Styled, div, px};
use umuryango_i18n::t;

use crate::RootView;
use crate::common::{
    Button, ButtonSize, Card, CardAction, CardContent, CardHeader, CardSize, CardTitle, Switch,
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
    let prefs = state.notification_prefs;
    let toggles = [
        (
            "transaction_alerts",
            "settings-notif-tx",
            prefs.transaction_alerts,
            t(loc, "settings.notif_transactions"),
            t(loc, "settings.notif_transactions_desc"),
        ),
        (
            "loan_and_handover_reminders",
            "settings-notif-reminders",
            prefs.loan_and_handover_reminders,
            t(loc, "settings.notif_reminders"),
            t(loc, "settings.notif_reminders_desc"),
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
                        CardTitle::new(t(loc, "settings.notifications_prefs"))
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
                                    div()
                                        .w_full()
                                        .p(px(10.0))
                                        .rounded(theme.radius_md())
                                        .bg(theme.bg_canvas)
                                        .border_1()
                                        .border_color(if item.is_read {
                                            theme.border_subtle.opacity(0.5)
                                        } else {
                                            theme.accent_primary.opacity(0.6)
                                        })
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(10.0))
                                        .child(app_icon(
                                            AppIcon::Bell,
                                            IconSize::Sm,
                                            if item.is_read {
                                                IconTone::Muted
                                            } else {
                                                IconTone::AccentPrimary
                                            },
                                            theme,
                                        ))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_xs()
                                                .text_color(theme.text_primary)
                                                .child(item.message.clone()),
                                        )
                                        .into_any_element()
                                })
                                .collect()
                        }),
                ),
        )
}
