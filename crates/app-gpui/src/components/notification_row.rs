//! Shared notification item card displaying actor `Avatar`, overlaid event `AppIcon`,
//! timestamp, unread indicator, and direct navigation to the target screen.

use chrono::Utc;
use gpui_kit::{
    Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use umuryango_core_domain::BirthdayReminderStage;
use umuryango_core_domain::realtime::RealtimeEvent;

use crate::RootView;
use crate::common::{Avatar, AvatarSize, PresetRadius};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::state::{AppState, NotificationItem, ProjectsFilter, Screen, SettingsSubpage};
use crate::theme::SemanticTheme;
use crate::updater::UpdateStatus;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotificationEventMeta {
    pub icon: AppIcon,
    pub tone: IconTone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationTarget {
    Screen(Screen),
    ProjectsFilter(Screen, ProjectsFilter),
    SettingsSubpage(SettingsSubpage),
    AppUpdate,
}

pub fn notification_event_meta(event: &RealtimeEvent) -> NotificationEventMeta {
    let (icon, tone) = match event {
        RealtimeEvent::IncomeAdded { .. } => (AppIcon::Income, IconTone::Income),
        RealtimeEvent::ExpenseLogged { .. } => (AppIcon::Expense, IconTone::Expense),
        RealtimeEvent::HandoverCompleted { .. } => (AppIcon::Handover, IconTone::Default),
        RealtimeEvent::ProjectOrLoanUpdated { entity_type, .. } => {
            if entity_type.eq_ignore_ascii_case("loan") {
                (AppIcon::Loans, IconTone::Default)
            } else {
                (AppIcon::Projects, IconTone::Default)
            }
        }
        RealtimeEvent::FamilyJoinRequested { .. } => (AppIcon::UserPlus, IconTone::Info),
        RealtimeEvent::FamilyJoinApproved { .. } => (AppIcon::Check, IconTone::Income),
        RealtimeEvent::FamilyJoinDeclined { .. } => (AppIcon::Close, IconTone::Expense),
        RealtimeEvent::FamilyActivity { activity_kind, .. } => match activity_kind.as_str() {
            "project_created" | "project_allocated" | "event_created" | "task_created" => {
                (AppIcon::Projects, IconTone::Default)
            }
            "project_completed" => (AppIcon::Projects, IconTone::Income),
            "loan_created" | "loan_repaid" => (AppIcon::Loans, IconTone::Default),
            "plan_created" | "plan_allocated" => (AppIcon::FuturePlans, IconTone::Income),
            "wallet_created" => (AppIcon::PersonalWallet, IconTone::Income),
            "category_created" | "category_updated" | "transaction_updated" => {
                (AppIcon::Transactions, IconTone::Default)
            }
            "category_deleted" | "transaction_deleted" => (AppIcon::Transactions, IconTone::Muted),
            "member_joined" => (AppIcon::UserPlus, IconTone::Income),
            "member_role_updated" => (AppIcon::Members, IconTone::Default),
            "member_removed" | "join_declined" => (AppIcon::UserRemove, IconTone::Expense),
            "family_updated" => (AppIcon::FamilyLedger, IconTone::Default),
            _ => (AppIcon::Bell, IconTone::Muted),
        },
        RealtimeEvent::BirthdayReminder { stage, .. } => (
            AppIcon::Calendar,
            if matches!(
                stage,
                BirthdayReminderStage::DayOf | BirthdayReminderStage::OneDay
            ) {
                IconTone::Info
            } else {
                IconTone::Default
            },
        ),
        RealtimeEvent::AppUpdateAvailable { is_mandatory, .. } => (
            AppIcon::UpdateAvailable,
            if *is_mandatory {
                IconTone::Expense
            } else {
                IconTone::Income
            },
        ),
    };

    NotificationEventMeta { icon, tone }
}

pub fn notification_target(event: &RealtimeEvent) -> NotificationTarget {
    match event {
        RealtimeEvent::IncomeAdded { .. }
        | RealtimeEvent::ExpenseLogged { .. }
        | RealtimeEvent::HandoverCompleted { .. } => {
            NotificationTarget::Screen(Screen::Transactions)
        }
        RealtimeEvent::ProjectOrLoanUpdated { entity_type, .. } => {
            if entity_type.eq_ignore_ascii_case("loan") {
                NotificationTarget::Screen(Screen::Loans)
            } else {
                NotificationTarget::Screen(Screen::Projects)
            }
        }
        RealtimeEvent::FamilyJoinRequested { .. }
        | RealtimeEvent::FamilyJoinApproved { .. }
        | RealtimeEvent::FamilyJoinDeclined { .. } => NotificationTarget::Screen(Screen::Members),
        RealtimeEvent::FamilyActivity { activity_kind, .. } => match activity_kind.as_str() {
            "project_created" | "project_allocated" | "project_completed" | "event_created"
            | "task_created" => NotificationTarget::Screen(Screen::Projects),
            "loan_created" | "loan_repaid" => NotificationTarget::Screen(Screen::Loans),
            "plan_created" | "plan_allocated" => NotificationTarget::Screen(Screen::Plans),
            "wallet_created" => NotificationTarget::Screen(Screen::Dashboard),
            "category_created"
            | "category_updated"
            | "category_deleted"
            | "transaction_updated"
            | "transaction_deleted" => NotificationTarget::Screen(Screen::Transactions),
            "member_joined" | "member_role_updated" | "member_removed" | "join_declined" => {
                NotificationTarget::Screen(Screen::Members)
            }
            "family_updated" => NotificationTarget::SettingsSubpage(SettingsSubpage::Family),
            _ => NotificationTarget::Screen(Screen::Dashboard),
        },
        RealtimeEvent::BirthdayReminder { .. } => {
            NotificationTarget::ProjectsFilter(Screen::Projects, ProjectsFilter::Events)
        }
        RealtimeEvent::AppUpdateAvailable { .. } => NotificationTarget::AppUpdate,
    }
}

pub struct NotificationRow;

impl NotificationRow {
    pub fn render(
        id: impl Into<ElementId>,
        item: &NotificationItem,
        state: &AppState,
        compact: bool,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let meta = notification_event_meta(&item.event);
        let target = notification_target(&item.event);
        let actor_profile = item.event.actor_profile();
        let today = Utc::now().date_naive();
        let formatted_time = if item.timestamp.date_naive() == today {
            item.timestamp.format("%H:%M").to_string()
        } else {
            item.timestamp.format("%b %d, %H:%M").to_string()
        };

        let actor_title = actor_profile
            .map(|(name, _)| name.to_string())
            .unwrap_or_else(|| "Familion".to_string());

        let media = if let Some((actor_name, embedded_avatar)) = actor_profile {
            let resolved_avatar =
                embedded_avatar.or_else(|| state.resolve_actor_avatar(actor_name));
            div()
                .relative()
                .w(px(40.0))
                .h(px(40.0))
                .flex_shrink_0()
                .child(Avatar::from_profile(
                    actor_name,
                    resolved_avatar,
                    AvatarSize::Lg,
                    theme,
                ))
                .child(
                    div()
                        .absolute()
                        .bottom(px(-2.0))
                        .right(px(-2.0))
                        .w(px(20.0))
                        .h(px(20.0))
                        .rounded(PresetRadius::FULL)
                        .bg(theme.bg_surface)
                        .border_1()
                        .border_color(theme.border_subtle)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(app_icon(meta.icon, IconSize::Xs, meta.tone, theme)),
                )
                .into_any_element()
        } else {
            div()
                .w(px(40.0))
                .h(px(40.0))
                .flex_shrink_0()
                .rounded(PresetRadius::FULL)
                .bg(theme.bg_surface)
                .border_1()
                .border_color(theme.border_subtle)
                .flex()
                .items_center()
                .justify_center()
                .child(app_icon(meta.icon, IconSize::Md, meta.tone, theme))
                .into_any_element()
        };

        let pad = if compact { 10.0 } else { 14.0 };
        let row_bg = if item.is_read {
            theme.bg_surface
        } else {
            theme.bg_elevated
        };
        let row_border = if item.is_read {
            theme.border_subtle
        } else {
            theme.ring.opacity(0.45)
        };
        let hover_bg = theme.bg_elevated;
        let hover_border = theme.ring.opacity(0.75);

        div()
            .id(id)
            .w_full()
            .p(px(pad))
            .rounded(theme.radius_lg())
            .bg(row_bg)
            .border_1()
            .border_color(row_border)
            .flex()
            .flex_row()
            .items_start()
            .gap(px(12.0))
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg).border_color(hover_border))
            .on_click(cx.listener(move |this, _, _, cx| match target {
                NotificationTarget::Screen(screen) => {
                    this.select_screen(screen, cx);
                }
                NotificationTarget::ProjectsFilter(screen, filter) => {
                    this.set_projects_filter(filter, cx);
                    this.select_screen(screen, cx);
                }
                NotificationTarget::SettingsSubpage(subpage) => {
                    this.select_screen(Screen::Settings, cx);
                    this.open_settings_subpage(subpage, cx);
                }
                NotificationTarget::AppUpdate => {
                    if matches!(this.state.updater.status, UpdateStatus::Available { .. }) {
                        this.start_binary_update(cx);
                    } else {
                        this.select_screen(Screen::Settings, cx);
                        this.open_settings_subpage(SettingsSubpage::About, cx);
                    }
                }
            }))
            .child(media)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text_primary)
                                    .child(actor_title),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .flex_shrink_0()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.text_muted)
                                            .child(formatted_time),
                                    )
                                    .children((!item.is_read).then(|| {
                                        div()
                                            .w(px(8.0))
                                            .h(px(8.0))
                                            .rounded(PresetRadius::FULL)
                                            .bg(theme.income_color)
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .text_sm()
                            .font_weight(if item.is_read {
                                FontWeight::NORMAL
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if item.is_read {
                                theme.text_secondary
                            } else {
                                theme.text_primary
                            })
                            .child(item.message.clone()),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use uuid::Uuid;

    use super::*;

    #[test]
    fn birthday_reminder_uses_calendar_icon_and_routes_to_events_tab() {
        let day_of_event = RealtimeEvent::BirthdayReminder {
            family_id: Uuid::new_v4(),
            member_user_id: Uuid::new_v4(),
            member_name: "Mama".to_string(),
            member_avatar_url: None,
            birthday_date: NaiveDate::from_ymd_opt(2026, 12, 6).unwrap(),
            stage: BirthdayReminderStage::DayOf,
            turning_age: Some(50),
        };
        assert_eq!(
            notification_event_meta(&day_of_event),
            NotificationEventMeta {
                icon: AppIcon::Calendar,
                tone: IconTone::Info,
            }
        );
        assert_eq!(
            notification_target(&day_of_event),
            NotificationTarget::ProjectsFilter(Screen::Projects, ProjectsFilter::Events)
        );

        let one_month_event = RealtimeEvent::BirthdayReminder {
            family_id: Uuid::new_v4(),
            member_user_id: Uuid::new_v4(),
            member_name: "Keza".to_string(),
            member_avatar_url: None,
            birthday_date: NaiveDate::from_ymd_opt(2027, 1, 6).unwrap(),
            stage: BirthdayReminderStage::OneMonth,
            turning_age: Some(25),
        };
        assert_eq!(
            notification_event_meta(&one_month_event),
            NotificationEventMeta {
                icon: AppIcon::Calendar,
                tone: IconTone::Default,
            }
        );
        assert_eq!(
            notification_target(&one_month_event),
            NotificationTarget::ProjectsFilter(Screen::Projects, ProjectsFilter::Events)
        );
    }
}
