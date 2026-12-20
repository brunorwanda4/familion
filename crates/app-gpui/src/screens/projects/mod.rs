//! Unified Projects, Events & Birthdays, and Household To-Do List Planning Board (`Screen::Projects`).

pub mod hero_card;
pub mod item_cards;
pub mod metrics;

use chrono::Utc;
use gpui_kit::{
    Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use umuryango_i18n::t;

use crate::RootView;
use crate::common::{Button, ButtonSize};
use crate::components::icon::AppIcon;
use crate::components::money::SegmentedTabBar;
use crate::hooks::use_mobile::is_mobile;
use crate::state::{ActiveModal, AppState, ProjectsFilter};
use crate::theme::SemanticTheme;

use self::hero_card::ProjectsHeroCard;
use self::item_cards::ProjectsSections;
use self::metrics::ProjectsBoardSnapshot;

pub struct ProjectsScreen;

impl ProjectsScreen {
    pub const fn show_page_header(mobile: bool) -> bool {
        !mobile
    }

    pub fn render(
        id: impl Into<ElementId>,
        state: &AppState,
        theme: &SemanticTheme,
        window: &Window,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let mobile = is_mobile(window);
        let locale = state.locale;
        let now = Utc::now();
        let snap = ProjectsBoardSnapshot::compute(state, now, theme);

        let h_pad = if mobile { 14.0 } else { 24.0 };
        let top_pad = if mobile { 14.0 } else { 24.0 };
        let filter = state.projects_filter;

        let tab_labels = vec![
            t(locale, "projects.tab_all"),
            t(locale, "projects.tab_savings"),
            t(locale, "projects.tab_events"),
            t(locale, "projects.tab_tasks"),
        ];

        let mut content = div()
            .w_full()
            .max_w(px(960.0))
            .mx_auto()
            .flex()
            .flex_col()
            .gap(px(14.0));

        if Self::show_page_header(mobile) {
            content = content.child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_primary)
                            .child(t(locale, "projects.title")),
                    )
                    .child(
                        Button::new("projects-add-btn")
                            .size(ButtonSize::Sm)
                            .icon_start(AppIcon::Add)
                            .label(t(locale, "projects.new_project"))
                            .theme(theme)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_modal(ActiveModal::AddProject, window, cx);
                            })),
                    ),
            );
        }

        content = content
            // Top Projects & Savings Committed Hero Card
            .child(ProjectsHeroCard::render(&snap.hero, locale, mobile, theme))
            // 4-tab filter bar: All | Savings Projects | Events & Birthdays | To-Do List
            .child(SegmentedTabBar::render(
                "projects-filter-tabs",
                &tab_labels,
                filter.to_index(),
                theme,
                cx,
                |idx, this, _, cx| {
                    this.set_projects_filter(ProjectsFilter::from_index(idx), cx);
                },
            ));

        if matches!(filter, ProjectsFilter::All | ProjectsFilter::Savings) {
            content = content.child(ProjectsSections::render_savings_section(
                &snap.savings_cards,
                locale,
                theme,
                cx,
            ));
        }

        if filter == ProjectsFilter::All {
            if mobile {
                content = content
                    .child(ProjectsSections::render_events_section(
                        &snap.event_rows,
                        locale,
                        theme,
                        cx,
                    ))
                    .child(ProjectsSections::render_tasks_section(
                        &snap.task_rows,
                        locale,
                        theme,
                        cx,
                    ));
            } else {
                content = content.child(
                    div()
                        .w_full()
                        .grid()
                        .grid_cols(2)
                        .gap(px(14.0))
                        .child(ProjectsSections::render_events_section(
                            &snap.event_rows,
                            locale,
                            theme,
                            cx,
                        ))
                        .child(ProjectsSections::render_tasks_section(
                            &snap.task_rows,
                            locale,
                            theme,
                            cx,
                        )),
                );
            }
        } else if filter == ProjectsFilter::Events {
            content = content.child(ProjectsSections::render_events_section(
                &snap.event_rows,
                locale,
                theme,
                cx,
            ));
        } else if filter == ProjectsFilter::Tasks {
            content = content.child(ProjectsSections::render_tasks_section(
                &snap.task_rows,
                locale,
                theme,
                cx,
            ));
        }

        div()
            .id(id)
            .flex_1()
            .w_full()
            .h_full()
            .overflow_y_scroll()
            .pt(px(top_pad))
            .pb(px(28.0) + state.safe_area.total_bottom_px())
            .pl(px(h_pad) + state.safe_area.left_px())
            .pr(px(h_pad) + state.safe_area.right_px())
            .bg(theme.bg_canvas)
            .font_family(theme.font_family)
            .child(content)
    }
}

#[cfg(test)]
mod tests {
    use super::ProjectsScreen;

    #[test]
    fn projects_page_header_renders_only_on_non_mobile() {
        assert!(ProjectsScreen::show_page_header(false));
        assert!(!ProjectsScreen::show_page_header(true));
    }
}
