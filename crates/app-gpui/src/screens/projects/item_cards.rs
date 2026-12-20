//! Section cards for Savings Projects, Upcoming Events & Birthdays, and Household To-Do Tasks.

use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use umuryango_i18n::{Locale, t};

use crate::RootView;
use crate::common::{
    Badge, Button, ButtonSize, ButtonVariant, Checkbox, PresetRadius, ProgressIndicator,
    ProgressTrack,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::state::ActiveModal;
use crate::theme::SemanticTheme;

use super::metrics::{EventRowItem, SavingsCardItem, TaskRowItem};

pub struct ProjectsSections;

impl ProjectsSections {
    pub fn render_savings_section(
        items: &[SavingsCardItem],
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .w_full()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text_primary)
                    .child(t(locale, "projects.section_linked_savings")),
            )
            .child(if items.is_empty() {
                render_section_empty(
                    "projects-empty-savings",
                    &t(locale, "projects.empty_savings"),
                    locale,
                    theme,
                    cx,
                )
                .into_any_element()
            } else {
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .children(
                        items
                            .iter()
                            .enumerate()
                            .map(|(idx, item)| render_savings_card(idx, item, locale, theme, cx)),
                    )
                    .into_any_element()
            })
    }

    pub fn render_events_section(
        items: &[EventRowItem],
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        div()
            .w_full()
            .p(px(14.0))
            .rounded(theme.radius_xl())
            .bg(theme.bg_surface)
            .border_1()
            .border_color(theme.border_subtle)
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .w_full()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text_primary)
                    .child(t(locale, "projects.section_events")),
            )
            .child(if items.is_empty() {
                render_section_empty(
                    "projects-empty-events",
                    &t(locale, "projects.empty_events"),
                    locale,
                    theme,
                    cx,
                )
                .into_any_element()
            } else {
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(items.iter().map(|item| render_event_row(item, theme, cx)))
                    .into_any_element()
            })
    }

    pub fn render_tasks_section(
        items: &[TaskRowItem],
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        div()
            .w_full()
            .p(px(14.0))
            .rounded(theme.radius_xl())
            .bg(theme.bg_surface)
            .border_1()
            .border_color(theme.border_subtle)
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .w_full()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text_primary)
                    .child(t(locale, "projects.section_tasks")),
            )
            .child(if items.is_empty() {
                render_section_empty(
                    "projects-empty-tasks",
                    &t(locale, "projects.empty_tasks"),
                    locale,
                    theme,
                    cx,
                )
                .into_any_element()
            } else {
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(items.iter().map(|item| render_task_row(item, theme, cx)))
                    .into_any_element()
            })
    }
}

fn render_savings_card(
    idx: usize,
    item: &SavingsCardItem,
    locale: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let project_id = item.id;
    let title_for_modal = item.title.clone();
    let remaining = item.remaining;
    let wallet_name = item.wallet_name.clone();
    let is_dark = theme.mode.is_dark();

    div()
        .id(format!("savings-project-card-{idx}-{project_id}"))
        .w_full()
        .p(px(14.0))
        .rounded(theme.radius_xl())
        .bg(theme.bg_surface)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        .gap(px(10.0))
        // Top: Title + countdown/wallet on left, + Allocate pill on right
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_start()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.text_primary)
                                .child(item.title.clone()),
                        )
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_xs()
                                .text_color(theme.text_muted)
                                .child(item.subtitle.clone()),
                        ),
                )
                .child(if item.is_completed {
                    Badge::new(t(locale, "projects.status_completed"))
                        .secondary()
                        .theme(theme)
                        .into_any_element()
                } else {
                    div()
                        .id(format!("savings-allocate-btn-{project_id}"))
                        .flex_shrink_0()
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(theme.radius_md())
                        .bg(theme.primary)
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.primary_hover))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_modal(
                                ActiveModal::AllocateProject {
                                    project_id,
                                    title: title_for_modal.clone(),
                                    remaining,
                                    wallet_name: wallet_name.clone(),
                                },
                                window,
                                cx,
                            );
                        }))
                        .child(app_icon(
                            AppIcon::Add,
                            IconSize::Xs,
                            if is_dark {
                                IconTone::Default
                            } else {
                                IconTone::OnPrimaryButton
                            },
                            theme,
                        ))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(gpui_kit::white())
                                .child(t(locale, "projects.allocate_short_btn")),
                        )
                        .into_any_element()
                }),
        )
        // Middle: Allocated / Target RWF + pct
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
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text_primary)
                        .child(item.progress_text.clone()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(item.bar_color)
                        .child(format!("{}%", item.pct.clamp(0, 100))),
                ),
        )
        // Progress bar track
        .child(
            ProgressTrack::new()
                .h(px(5.0))
                .rounded(PresetRadius::FULL)
                .bg(theme.bg_elevated)
                .theme(theme)
                .child(
                    ProgressIndicator::new(item.pct.clamp(0, 100) as f32)
                        .color(item.bar_color)
                        .rounded(PresetRadius::FULL)
                        .theme(theme),
                ),
        )
}

fn render_event_row(
    item: &EventRowItem,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let project_id = item.id;
    let is_linked = item.is_linked;
    let is_birthday = item.is_birthday;
    let is_birthday_today = item.is_birthday_today;
    let title_for_modal = item.title.clone();
    let remaining = item.remaining;
    let wallet_name = item.wallet_name.clone();

    let mut row = div()
        .id(format!("event-project-row-{project_id}"))
        .w_full()
        .p(px(10.0))
        .rounded(theme.radius_md())
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(if is_birthday_today {
            theme.primary.opacity(0.65)
        } else {
            theme.border_subtle
        })
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        // Red rounded MMM / DD calendar badge
        .child(
            div()
                .w(px(38.0))
                .h(px(38.0))
                .flex_shrink_0()
                .rounded(theme.radius_md())
                .bg(if is_birthday_today {
                    theme.primary_hover
                } else {
                    theme.primary
                })
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(8.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(gpui_kit::white())
                        .child(item.month_badge.clone()),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(gpui_kit::white())
                        .child(item.day_badge.clone()),
                ),
        )
        // Event Title + optional organizer/birthday details
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child(item.title.clone()),
                )
                .children(item.organizer_subtitle.as_ref().map(|sub| {
                    div()
                        .w_full()
                        .truncate()
                        .text_size(px(11.0))
                        .text_color(theme.text_muted)
                        .child(sub.clone())
                })),
        )
        // Right Status: Linked X% Funded (green), Birthday countdown/Today, or No Money Needed
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(5.0))
                .children(is_birthday.then(|| {
                    app_icon(
                        AppIcon::Calendar,
                        IconSize::Xs,
                        if is_birthday_today {
                            IconTone::AccentPrimary
                        } else {
                            IconTone::Muted
                        },
                        theme,
                    )
                }))
                .child(
                    div()
                        .text_xs()
                        .font_weight(if is_birthday_today {
                            FontWeight::BOLD
                        } else if is_linked {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if is_linked {
                            theme.income_color
                        } else if is_birthday_today {
                            theme.primary
                        } else {
                            theme.text_muted
                        })
                        .child(item.status_text.clone()),
                ),
        );

    if is_linked {
        row = row
            .cursor_pointer()
            .hover(|s| s.border_color(theme.primary.opacity(0.65)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_modal(
                    ActiveModal::AllocateProject {
                        project_id,
                        title: title_for_modal.clone(),
                        remaining,
                        wallet_name: wallet_name.clone(),
                    },
                    window,
                    cx,
                );
            }));
    }

    row
}

fn render_task_row(
    item: &TaskRowItem,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let project_id = item.id;
    let is_completed = item.is_completed;
    let view_row = cx.entity().clone();
    let view_cb = cx.entity().clone();

    div()
        .id(format!("task-project-row-{project_id}"))
        .w_full()
        .px(px(10.0))
        .py(px(11.0))
        .rounded(theme.radius_md())
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .cursor_pointer()
        .hover(|s| s.border_color(theme.primary.opacity(0.65)))
        .on_click(move |_, _, cx| {
            view_row.update(cx, |this, cx| {
                this.toggle_project_task_completion(project_id, cx);
            });
        })
        .child(
            Checkbox::new(format!("task-checkbox-{project_id}"))
                .checked(is_completed)
                .checked_color(theme.income_color)
                .box_radius(theme.radius_sm())
                .theme(theme)
                .on_change(move |_, _, cx| {
                    view_cb.update(cx, |this, cx| {
                        this.toggle_project_task_completion(project_id, cx);
                    });
                }),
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
                        .w_full()
                        .truncate()
                        .text_sm()
                        .font_weight(if is_completed {
                            FontWeight::NORMAL
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if is_completed {
                            theme.text_muted
                        } else {
                            theme.text_primary
                        })
                        .child(item.title.clone()),
                )
                .children(item.assignee_subtitle.as_ref().map(|sub| {
                    div()
                        .w_full()
                        .truncate()
                        .text_size(px(11.0))
                        .text_color(theme.text_muted)
                        .child(sub.clone())
                })),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_xs()
                .text_color(theme.text_muted)
                .child(item.due_label.clone()),
        )
}

fn render_section_empty(
    id: &'static str,
    message: &str,
    locale: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    div()
        .w_full()
        .py(px(18.0))
        .px(px(14.0))
        .rounded(theme.radius_lg())
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .child(
            div()
                .text_center()
                .text_xs()
                .text_color(theme.text_muted)
                .child(message.to_string()),
        )
        .child(
            Button::new(id)
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Xs)
                .icon_start(AppIcon::Add)
                .label(t(locale, "projects.new_project"))
                .theme(theme)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_modal(ActiveModal::AddProject, window, cx);
                })),
        )
}
