//! Dedicated responsive Notifications Page (`Screen::Notifications`).

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, ElementId, FontWeight, IntoElement, ParentElement, Styled, Window, div, px,
};
use umuryango_i18n::t;

use crate::RootView;
use crate::common::{
    Badge, Button, ButtonSize, ButtonVariant, Empty, EmptyDescription, EmptyHeader, EmptyMedia,
    PresetRadius,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::components::notification_row::NotificationRow;
use crate::hooks::use_mobile::is_mobile;
use crate::state::{AppState, Screen, SettingsSubpage};
use crate::theme::SemanticTheme;

pub struct NotificationsScreen;

impl NotificationsScreen {
    pub fn render(
        id: impl Into<ElementId>,
        state: &AppState,
        theme: &SemanticTheme,
        window: &Window,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let mobile = is_mobile(window);
        let loc = state.locale;
        let horizontal_pad = if mobile { 12.0 } else { 24.0 };
        let top_pad = if mobile { 14.0 } else { 24.0 };

        let filtered: Vec<_> = state
            .notifications
            .iter()
            .filter(|n| !state.notifications_unread_only || !n.is_read)
            .collect();

        let filter_row = render_filter_pills(state, theme, cx);

        let mut body = div()
            .w_full()
            .max_w(px(760.0))
            .mx_auto()
            .flex()
            .flex_col()
            .gap(px(16.0));

        if !mobile {
            body = body.child(render_desktop_header(state, theme, cx));
        }

        body = body.child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(filter_row)
                .children(mobile.then(|| {
                    Button::new("notif-mobile-mark-all-read")
                        .outline()
                        .size(ButtonSize::Xs)
                        .icon_start(AppIcon::Check)
                        .label(t(loc, "notifications.mark_all_read"))
                        .disabled(state.unread_notifications_count == 0)
                        .theme(theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.mark_all_notifications_read(cx);
                        }))
                })),
        );

        if filtered.is_empty() {
            body = body.child(
                Empty::new()
                    .bordered(true)
                    .p(px(32.0))
                    .bg(theme.bg_surface)
                    .theme(theme)
                    .child(
                        EmptyHeader::new()
                            .child(EmptyMedia::from_icon(AppIcon::Bell).theme(theme))
                            .child(
                                EmptyDescription::new(t(loc, "notifications.empty")).theme(theme),
                            ),
                    ),
            );
        } else {
            body = body.child(div().w_full().flex().flex_col().gap(px(10.0)).children(
                filtered.into_iter().map(|item| {
                    NotificationRow::render(
                        format!("notif-page-row-{}", item.id),
                        item,
                        state,
                        false,
                        theme,
                        cx,
                    )
                }),
            ));
        }

        div()
            .id(id)
            .flex_1()
            .w_full()
            .h_full()
            .pt(px(top_pad))
            .pb(px(24.0) + state.safe_area.total_bottom_px())
            .pl(px(horizontal_pad) + state.safe_area.left_px())
            .pr(px(horizontal_pad) + state.safe_area.right_px())
            .overflow_y_scroll()
            .bg(theme.bg_canvas)
            .font_family(theme.font_family)
            .child(body)
    }
}

fn render_desktop_header(
    state: &AppState,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = state.locale;
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_2xl()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.text_primary)
                                .child(t(loc, "notifications.title")),
                        )
                        .children((state.unread_notifications_count > 0).then(|| {
                            Badge::new(state.unread_notifications_count.to_string())
                                .px(px(7.0))
                                .py(px(2.0))
                                .bg(theme.primary)
                                .text_color(gpui_kit::white())
                                .theme(theme)
                        })),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.text_muted)
                        .child(t(loc, "notifications.subtitle")),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    Button::new("notif-desktop-mark-all-read")
                        .outline()
                        .size(ButtonSize::Sm)
                        .icon_start(AppIcon::Check)
                        .label(t(loc, "notifications.mark_all_read"))
                        .disabled(state.unread_notifications_count == 0)
                        .theme(theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.mark_all_notifications_read(cx);
                        })),
                )
                .child(
                    Button::new("notif-desktop-settings-btn")
                        .outline()
                        .size(ButtonSize::IconSm)
                        .theme(theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.select_screen(Screen::Settings, cx);
                            this.open_settings_subpage(SettingsSubpage::Notifications, cx);
                        }))
                        .child(app_icon(
                            AppIcon::Settings,
                            IconSize::Sm,
                            IconTone::Default,
                            theme,
                        )),
                ),
        )
}

fn render_filter_pills(
    state: &AppState,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = state.locale;
    let unread_only = state.notifications_unread_only;
    let unread_label = if state.unread_notifications_count > 0 {
        format!(
            "{} ({})",
            t(loc, "notifications.filter_unread"),
            state.unread_notifications_count
        )
    } else {
        t(loc, "notifications.filter_unread")
    };

    div()
        .p(px(3.0))
        .rounded(PresetRadius::MD)
        .bg(theme.bg_surface)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.0))
        .child(
            Button::new("notif-filter-all")
                .size(ButtonSize::Xs)
                .variant(if !unread_only {
                    ButtonVariant::Default
                } else {
                    ButtonVariant::Ghost
                })
                .label(t(loc, "money_page.filter_all"))
                .theme(theme)
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.state.notifications_unread_only {
                        this.state.notifications_unread_only = false;
                        cx.notify();
                    }
                })),
        )
        .child(
            Button::new("notif-filter-unread")
                .size(ButtonSize::Xs)
                .variant(if unread_only {
                    ButtonVariant::Default
                } else {
                    ButtonVariant::Ghost
                })
                .label(unread_label)
                .theme(theme)
                .on_click(cx.listener(|this, _, _, cx| {
                    if !this.state.notifications_unread_only {
                        this.state.notifications_unread_only = true;
                        cx.notify();
                    }
                })),
        )
}
