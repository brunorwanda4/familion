//! Root Settings grouped vertical list matching the clean mobile-first reference design.

use gpui_kit::prelude::*;
use gpui_kit::{Context, IntoElement, ParentElement, Styled, div, px};
use umuryango_core_domain::models::{FamilyRole, ThemePreferenceMode};
use umuryango_i18n::{Locale, t};

use super::{settings_list_row, settings_list_row_with_leading, settings_section_label};
use crate::RootView;
use crate::common::avatar::normalize_avatar_url;
use crate::common::{Avatar, AvatarSize, Button, Separator};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::state::{AppState, SettingsSubpage};
use crate::theme::SemanticTheme;

pub(super) fn render(
    state: &AppState,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = state.locale;
    let language_value = match loc {
        Locale::En => t(loc, "auth.locale_english"),
        Locale::Rw => t(loc, "auth.locale_kinyarwanda"),
    };
    let appearance_value = match state.theme_preference {
        ThemePreferenceMode::System => t(loc, "settings.appearance_system"),
        ThemePreferenceMode::Light => t(loc, "common.light_mode"),
        ThemePreferenceMode::Dark => t(loc, "common.dark_mode"),
    };
    let active_family_sub = state
        .active_family_name
        .clone()
        .or_else(|| state.families.first().map(|f| f.name.clone()))
        .unwrap_or_else(|| t(loc, "settings.none_family"));

    let family_badge = state
        .families
        .iter()
        .find(|f| Some(f.id) == state.settings_family_id || Some(f.id) == state.active_family_id)
        .or_else(|| state.families.first())
        .map(|f| match f.role {
            FamilyRole::Head => t(loc, "members.role_head_short"),
            FamilyRole::Custodian => t(loc, "members.role_custodian_short"),
            FamilyRole::Member => t(loc, "members.role_member_short"),
        });

    let profile_sub = {
        let mut parts = Vec::new();
        if !state.user_name.trim().is_empty() {
            parts.push(state.user_name.trim().to_string());
        }
        if !state.user_phone.trim().is_empty() {
            parts.push(state.user_phone.trim().to_string());
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" · "))
        }
    };

    let profile_leading = if normalize_avatar_url(state.user_avatar_url.as_deref()).is_some() {
        Avatar::from_profile(
            &state.user_name,
            state.user_avatar_url.as_deref(),
            AvatarSize::Sm,
            theme,
        )
        .into_any_element()
    } else {
        app_icon(AppIcon::User, IconSize::Md, IconTone::Muted, theme).into_any_element()
    };

    let unread_val = (state.unread_notifications_count > 0)
        .then(|| state.unread_notifications_count.to_string());
    let devices_val =
        (!state.user_devices.is_empty()).then(|| state.user_devices.len().to_string());
    let version_val = format!("v{}", env!("CARGO_PKG_VERSION"));

    div()
        .id("settings-main-list")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(4.0))
        // Account group
        .child(settings_section_label(
            t(loc, "settings.section_account"),
            theme,
        ))
        .child(settings_list_row_with_leading(
            "settings-row-profile",
            profile_leading,
            t(loc, "settings.profile_title"),
            profile_sub,
            None,
            theme,
            cx.listener(|this, _, _, cx| {
                this.open_settings_subpage(SettingsSubpage::Profile, cx);
            }),
        ))
        .child(settings_list_row(
            "settings-row-family",
            AppIcon::FamilyLedger,
            t(loc, "settings.family_title"),
            Some(active_family_sub),
            family_badge,
            theme,
            cx.listener(|this, _, _, cx| {
                this.open_settings_subpage(SettingsSubpage::Family, cx);
            }),
        ))
        .child(
            div()
                .py(px(6.0))
                .child(Separator::horizontal().theme(theme)),
        )
        // Preferences group
        .child(settings_section_label(
            t(loc, "settings.preferences_title"),
            theme,
        ))
        .child(settings_list_row(
            "settings-row-language",
            AppIcon::Language,
            t(loc, "settings.language_short"),
            None,
            Some(language_value),
            theme,
            cx.listener(|this, _, _, cx| {
                this.open_settings_subpage(SettingsSubpage::Language, cx);
            }),
        ))
        .child(settings_list_row(
            "settings-row-appearance",
            AppIcon::Moon,
            t(loc, "settings.appearance_title"),
            None,
            Some(appearance_value),
            theme,
            cx.listener(|this, _, _, cx| {
                this.open_settings_subpage(SettingsSubpage::Appearance, cx);
            }),
        ))
        .child(settings_list_row(
            "settings-row-notifications",
            AppIcon::Bell,
            t(loc, "notifications.title"),
            None,
            unread_val,
            theme,
            cx.listener(|this, _, _, cx| {
                this.open_settings_subpage(SettingsSubpage::Notifications, cx);
            }),
        ))
        .child(
            div()
                .py(px(6.0))
                .child(Separator::horizontal().theme(theme)),
        )
        // Security & App group
        .child(settings_section_label(
            t(loc, "settings.section_security_app"),
            theme,
        ))
        .child(settings_list_row(
            "settings-row-devices",
            AppIcon::Device,
            t(loc, "settings.devices_title"),
            None,
            devices_val,
            theme,
            cx.listener(|this, _, _, cx| {
                this.open_settings_subpage(SettingsSubpage::Devices, cx);
            }),
        ))
        .child(settings_list_row(
            "settings-row-about",
            AppIcon::Info,
            t(loc, "settings.about_app"),
            None,
            Some(version_val),
            theme,
            cx.listener(|this, _, _, cx| {
                this.open_settings_subpage(SettingsSubpage::About, cx);
            }),
        ))
        // Destructive Log Out CTA
        .child(
            div().pt(px(16.0)).child(
                Button::new("settings-logout-btn")
                    .w_full()
                    .destructive()
                    .icon_start(AppIcon::Logout)
                    .label(t(loc, "auth.logout"))
                    .theme(theme)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.handle_logout(window, cx);
                    })),
            ),
        )
}
