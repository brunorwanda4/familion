use gpui_kit::{
    Context, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use rust_decimal::Decimal;
use umuryango_i18n::{Locale, t};
use uuid::Uuid;

use crate::RootView;
use crate::common::{
    Button, ButtonSize, ButtonVariant, PresetRadius, ProgressIndicator, ProgressTrack,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::state::{ActiveModal, MoneyTab, Screen};
use crate::theme::SemanticTheme;

/// Navigation or modal action target when clicking `Allocate` on a goal row.
#[derive(Debug, Clone)]
pub enum GoalTarget {
    FuturePlan {
        plan_id: Uuid,
        title: String,
    },
    Project {
        project_id: Uuid,
        title: String,
        remaining: Decimal,
        wallet_name: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalsHeaderAction {
    None,
    AddPlan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalsFooterAction {
    None,
    ProjectsScreen,
    SwitchToSavingsTab,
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
        Self::render_with_actions(
            id,
            items,
            GoalsHeaderAction::None,
            GoalsFooterAction::ProjectsScreen,
            None,
            locale,
            is_mobile,
            theme,
            cx,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_with_actions(
        id: &'static str,
        items: &[GoalProgressItem],
        header_action: GoalsHeaderAction,
        footer_action: GoalsFooterAction,
        empty_override: Option<String>,
        locale: Locale,
        is_mobile: bool,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let pad = if is_mobile { 16.0 } else { 20.0 };
        let bar_colors = [theme.warning_color, theme.income_color, theme.primary_hover];

        let mut header = div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text_primary)
                    .child(t(locale, "dashboard.future_plans_saving_title")),
            );

        if matches!(header_action, GoalsHeaderAction::AddPlan) {
            header = header.child(
                div()
                    .id(format!("{id}-header-add"))
                    .flex_shrink_0()
                    .px(px(12.0))
                    .py(px(6.0))
                    .rounded(PresetRadius::FULL)
                    .bg(theme.bg_canvas)
                    .border_1()
                    .border_color(theme.border_subtle)
                    .cursor_pointer()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(5.0))
                    .hover(|s| s.border_color(theme.primary.opacity(0.75)))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_modal(ActiveModal::AddPlan, window, cx);
                    }))
                    .child(app_icon(
                        AppIcon::Add,
                        IconSize::Xs,
                        IconTone::Default,
                        theme,
                    ))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text_primary)
                            .child(t(locale, "money_page.add_short_btn")),
                    ),
            );
        }

        let mut root = div()
            .id(id)
            .w_full()
            .h_full()
            .p(px(pad))
            .rounded(theme.radius_xl())
            .bg(theme.bg_surface)
            .border_1()
            .border_color(theme.border_subtle)
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(14.0))
            .child(header);

        if items.is_empty() {
            let use_add_plan = matches!(header_action, GoalsHeaderAction::AddPlan)
                || matches!(footer_action, GoalsFooterAction::SwitchToSavingsTab);
            let empty_msg = empty_override.unwrap_or_else(|| t(locale, "dashboard.no_goals_yet"));
            let btn_label = if use_add_plan {
                t(locale, "future_plans.new_plan")
            } else {
                t(locale, "projects.new_project")
            };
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
                            .child(empty_msg),
                    )
                    .child(
                        Button::new(format!("{id}-add-goal"))
                            .variant(ButtonVariant::Outline)
                            .size(ButtonSize::Xs)
                            .icon_start(AppIcon::Add)
                            .label(btn_label)
                            .theme(theme)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if use_add_plan {
                                    this.open_modal(ActiveModal::AddPlan, window, cx);
                                } else {
                                    this.select_screen(Screen::Projects, cx);
                                }
                            })),
                    ),
            );
        } else {
            root = root.child(div().w_full().flex().flex_col().gap(px(14.0)).children(
                items.iter().enumerate().map(|(idx, item)| {
                    let color = bar_colors[idx % bar_colors.len()];
                    render_goal_row(id, idx, item, color, locale, theme, cx)
                }),
            ));
        }

        if !matches!(footer_action, GoalsFooterAction::None) {
            root = root.child(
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
                    .on_click(cx.listener(move |this, _, _, cx| match footer_action {
                        GoalsFooterAction::ProjectsScreen => {
                            this.select_screen(Screen::Projects, cx);
                        }
                        GoalsFooterAction::SwitchToSavingsTab => {
                            this.set_money_tab(MoneyTab::Savings, cx);
                        }
                        GoalsFooterAction::None => {}
                    }))
                    .child(t(locale, "dashboard.view_all")),
            );
        }

        root
    }
}

fn render_goal_row(
    card_id: &'static str,
    idx: usize,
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
                        .id(format!("{card_id}-goal-alloc-{idx}-{}", item.id))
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
                            GoalTarget::Project {
                                project_id,
                                title,
                                remaining,
                                wallet_name,
                            } => {
                                this.open_modal(
                                    ActiveModal::AllocateProject {
                                        project_id: *project_id,
                                        title: title.clone(),
                                        remaining: *remaining,
                                        wallet_name: wallet_name.clone(),
                                    },
                                    window,
                                    cx,
                                );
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
