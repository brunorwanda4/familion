use gpui_kit::{
    Context, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use umuryango_i18n::{Locale, t};
use uuid::Uuid;

use crate::RootView;
use crate::common::{
    Button, ButtonSize, ButtonVariant, PresetRadius, ProgressIndicator, ProgressTrack,
};
use crate::components::icon::AppIcon;
use crate::state::{ActiveModal, Screen};
use crate::theme::SemanticTheme;

/// Navigation or modal action target when clicking `Allocate` on a goal row.
#[derive(Debug, Clone)]
pub enum GoalTarget {
    FuturePlan { plan_id: Uuid, title: String },
    Project,
}

/// Pre-formatted goal/project item rendered by [`GoalsProgressCard`].
#[derive(Debug, Clone)]
pub struct GoalProgressItem {
    pub id: Uuid,
    pub title: String,
    pub subtitle: String,
    pub pct: i32,
    pub show_pct_label: bool,
    pub target: GoalTarget,
}

/// Active family projects & future savings goals card (`Future Plans & Saving`).
pub struct GoalsProgressCard;

impl GoalsProgressCard {
    pub fn render(
        id: &'static str,
        items: &[GoalProgressItem],
        locale: Locale,
        is_mobile: bool,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let pad = if is_mobile { 16.0 } else { 20.0 };
        let bar_colors = [theme.warning_color, theme.income_color, theme.primary_hover];

        let mut root = div()
            .id(id)
            .w_full()
            .h_full()
            .p(px(pad))
            .rounded(PresetRadius::XL)
            .bg(theme.bg_surface)
            .border_1()
            .border_color(theme.border_subtle)
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(14.0))
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text_primary)
                    .child(t(locale, "dashboard.future_plans_saving_title")),
            );

        if items.is_empty() {
            root = root.child(
                div()
                    .w_full()
                    .py(px(18.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(t(locale, "dashboard.no_goals_yet")),
                    )
                    .child(
                        Button::new(format!("{id}-add-goal"))
                            .variant(ButtonVariant::Outline)
                            .size(ButtonSize::Xs)
                            .icon_start(AppIcon::Add)
                            .label(t(locale, "projects.new_project"))
                            .theme(theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.select_screen(Screen::Projects, cx);
                            })),
                    ),
            );
        } else {
            root = root.child(div().w_full().flex().flex_col().gap(px(14.0)).children(
                items.iter().enumerate().map(|(idx, item)| {
                    let color = bar_colors[idx % bar_colors.len()];
                    render_goal_row(item, color, locale, theme, cx)
                }),
            ));
        }

        root.child(
            div()
                .id(format!("{id}-view-all"))
                .w_full()
                .pt(px(8.0))
                .border_t_1()
                .border_color(theme.border_subtle.opacity(0.65))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_primary)
                .hover(|s| s.text_color(theme.primary_hover))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.select_screen(Screen::Projects, cx);
                }))
                .child(t(locale, "dashboard.view_all")),
        )
    }
}

fn render_goal_row(
    item: &GoalProgressItem,
    bar_color: Hsla,
    locale: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let target = item.target.clone();
    let alloc_label = t(locale, "dashboard.allocate_btn");

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.0))
        // Title + subtitle on left, Allocate pill button on right
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(10.0))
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
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.text_primary)
                                .child(item.title.clone()),
                        )
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(theme.text_muted)
                                .child(item.subtitle.clone()),
                        ),
                )
                .child(
                    div()
                        .id(format!("dash-goal-alloc-{}", item.id))
                        .flex_shrink_0()
                        .px(px(14.0))
                        .py(px(6.0))
                        .rounded(PresetRadius::FULL)
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(theme.border_subtle)
                        .cursor_pointer()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .hover(|s| s.border_color(theme.primary.opacity(0.75)))
                        .on_click(cx.listener(move |this, _, window, cx| match &target {
                            GoalTarget::FuturePlan { plan_id, title } => {
                                this.open_modal(
                                    ActiveModal::AllocatePlan {
                                        plan_id: *plan_id,
                                        title: title.clone(),
                                    },
                                    window,
                                    cx,
                                );
                            }
                            GoalTarget::Project => {
                                this.select_screen(Screen::Projects, cx);
                            }
                        }))
                        .child(alloc_label),
                ),
        )
        // Progress bar + optional percentage label
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(
                    div().flex_1().min_w_0().child(
                        ProgressTrack::new()
                            .h(px(4.5))
                            .rounded(PresetRadius::FULL)
                            .bg(theme.bg_elevated)
                            .theme(theme)
                            .child(
                                ProgressIndicator::new(item.pct.clamp(0, 100) as f32)
                                    .color(bar_color)
                                    .rounded(PresetRadius::FULL)
                                    .theme(theme),
                            ),
                    ),
                )
                .children(if item.show_pct_label {
                    Some(
                        div()
                            .flex_shrink_0()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text_muted)
                            .child(format!("{}%", item.pct.clamp(0, 100))),
                    )
                } else {
                    None
                }),
        )
}
