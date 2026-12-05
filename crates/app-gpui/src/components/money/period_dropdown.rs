//! Period selector dropdown shared by Money mobile navbar and desktop Money header.

use chrono::{DateTime, Datelike, Utc};
use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div, px,
};
use umuryango_i18n::{Locale, t};

use crate::RootView;
use crate::common::{
    DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuTrigger,
    PopoverAlign, PopoverSide, PresetRadius,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::screens::dashboard::formatters::DashboardPeriod;
use crate::state::AppState;
use crate::theme::SemanticTheme;

pub struct PeriodDropdown;

impl PeriodDropdown {
    pub fn short_label(period: DashboardPeriod, locale: Locale, now: DateTime<Utc>) -> String {
        match period {
            DashboardPeriod::CurrentMonth => t(locale, "money_page.period_this_month"),
            DashboardPeriod::PreviousMonth => t(locale, "money_page.period_last_month"),
            DashboardPeriod::ThisYear => {
                t(locale, "dashboard.period_this_year").replace("{year}", &now.year().to_string())
            }
            DashboardPeriod::AllTime => t(locale, "dashboard.period_all_time"),
        }
    }

    pub fn render(
        id: &'static str,
        state: &AppState,
        bordered: bool,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let now = Utc::now();
        let locale = state.locale;
        let active_period = DashboardPeriod::resolve(state, now);
        let active_label = Self::short_label(active_period, locale, now);

        let mut trigger_pill = div()
            .h(px(34.0))
            .px(px(10.0))
            .rounded(PresetRadius::MD)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .cursor_pointer()
            .hover(|s| s.bg(theme.bg_surface));

        if bordered {
            trigger_pill = trigger_pill
                .bg(theme.bg_surface)
                .border_1()
                .border_color(theme.border_subtle);
        }

        let trigger = DropdownMenuTrigger::new(format!("{id}-trigger")).child(
            trigger_pill
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text_muted)
                        .child(active_label),
                )
                .child(app_icon(
                    AppIcon::ChevronDown,
                    IconSize::Xs,
                    IconTone::Muted,
                    theme,
                )),
        );

        let mut group = DropdownMenuGroup::new();
        for period in DashboardPeriod::ALL {
            let is_active = period == active_period;
            let label = Self::short_label(period, locale, now);
            let mut item = DropdownMenuItem::new(format!("{id}-opt-{period:?}"), label)
                .icon(AppIcon::Calendar)
                .uppercase(false)
                .theme(theme)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_dashboard_period(period, cx);
                    this.set_period_menu_open(false, cx);
                }));
            if is_active {
                item = item.child(div().ml_auto().child(app_icon(
                    AppIcon::Check,
                    IconSize::Xs,
                    IconTone::AccentPrimary,
                    theme,
                )));
            }
            group = group.child(item);
        }

        let content = DropdownMenuContent::new()
            .side(PopoverSide::Bottom)
            .align(PopoverAlign::End)
            .side_offset(6.0)
            .w(px(184.0))
            .theme(theme)
            .child(group);

        DropdownMenu::new(id)
            .open(state.period_menu_open)
            .on_open_change(cx.listener(|this, next, _, cx| {
                this.set_period_menu_open(*next, cx);
            }))
            .trigger(trigger)
            .content(content)
    }
}
