//! Compact Time/Period selector and Download/Export controls shared between
//! the mobile Reports navbar and the borderless desktop Reports header.

use chrono::{Datelike, Duration, NaiveDate, Utc};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div, px,
};
use umuryango_i18n::{Locale, t};

use crate::RootView;
use crate::common::{
    Button, ButtonSize, DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem,
    DropdownMenuLabel, DropdownMenuSeparator, DropdownMenuTrigger, PopoverAlign, PopoverSide,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::screens::dashboard::formatters::{
    format_short_month_day, month_full_name, month_short_name,
};
use crate::state::{AppState, ReportPeriod};
use crate::theme::SemanticTheme;

use super::exporter::ExportFormat;

pub struct ReportNavControls;

impl ReportNavControls {
    /// Right-aligned compact `[Time ⌄] [Download ⌄]` cluster inside the mobile Reports navbar.
    pub fn render_mobile_right(
        state: &AppState,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .flex_shrink_0()
            .child(ReportTimeDropdown::render(
                "navbar-mobile-report-time",
                state,
                false,
                theme,
                cx,
            ))
            .child(ReportDownloadDropdown::render(
                "navbar-mobile-report-download",
                state,
                false,
                theme,
                cx,
            ))
    }

    /// Right-aligned `[Time ⌄] [Download ⌄]` + optional Mother's Report button for desktop header.
    pub fn render_desktop_actions(
        state: &AppState,
        is_family: bool,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let loc = state.locale;
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(ReportTimeDropdown::render(
                "report-desktop-time",
                state,
                true,
                theme,
                cx,
            ))
            .child(ReportDownloadDropdown::render(
                "report-desktop-download",
                state,
                true,
                theme,
                cx,
            ))
            .when(is_family, |d| {
                d.child(
                    Button::new("report-mothers-share-btn")
                        .size(ButtonSize::Sm)
                        .icon_start(AppIcon::Share)
                        .label(t(loc, "report.share_mothers_report"))
                        .bg(theme.income_color)
                        .theme(theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_report_share_dialog_open(true, cx);
                        })),
                )
            })
    }
}

pub struct ReportTimeDropdown;

impl ReportTimeDropdown {
    pub fn period_label(period: ReportPeriod, locale: Locale) -> String {
        match period {
            ReportPeriod::Day => t(locale, "report.tab_day"),
            ReportPeriod::Week => t(locale, "report.tab_week"),
            ReportPeriod::Month => t(locale, "report.tab_month"),
            ReportPeriod::Year => t(locale, "report.tab_year"),
            ReportPeriod::All => t(locale, "report.tab_all"),
        }
    }

    pub fn short_label(
        period: ReportPeriod,
        anchor: NaiveDate,
        today: NaiveDate,
        locale: Locale,
    ) -> String {
        match period {
            ReportPeriod::Day => {
                if anchor == today {
                    t(locale, "report.jump_today")
                } else {
                    format_short_month_day(locale, anchor)
                }
            }
            ReportPeriod::Week => {
                let offset = i64::from(anchor.weekday().num_days_from_monday());
                let start = anchor - Duration::days(offset);
                let end = start + Duration::days(6);
                if start <= today && today <= end {
                    t(locale, "report.this_week")
                } else {
                    format!(
                        "{} - {}",
                        format_short_month_day(locale, start),
                        format_short_month_day(locale, end)
                    )
                }
            }
            ReportPeriod::Month => {
                if anchor.year() == today.year() && anchor.month() == today.month() {
                    t(locale, "money_page.period_this_month")
                } else {
                    format!(
                        "{} {}",
                        month_short_name(locale, anchor.month()),
                        anchor.year()
                    )
                }
            }
            ReportPeriod::Year => anchor.year().to_string(),
            ReportPeriod::All => t(locale, "dashboard.period_all_time"),
        }
    }

    pub fn window_label(period: ReportPeriod, anchor: NaiveDate, locale: Locale) -> String {
        match period {
            ReportPeriod::Day => format!(
                "{} {:02}, {}",
                month_full_name(locale, anchor.month()),
                anchor.day(),
                anchor.year()
            ),
            ReportPeriod::Week => {
                let offset = i64::from(anchor.weekday().num_days_from_monday());
                let start = anchor - Duration::days(offset);
                let end = start + Duration::days(6);
                format!(
                    "{} - {} {}",
                    format_short_month_day(locale, start),
                    format_short_month_day(locale, end),
                    end.year()
                )
            }
            ReportPeriod::Month => {
                format!(
                    "{} {}",
                    month_full_name(locale, anchor.month()),
                    anchor.year()
                )
            }
            ReportPeriod::Year => anchor.year().to_string(),
            ReportPeriod::All => t(locale, "dashboard.period_all_time"),
        }
    }

    pub fn render(
        id: &'static str,
        state: &AppState,
        bordered: bool,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let today = Utc::now().date_naive();
        let locale = state.locale;
        let active_period = state.report_period;
        let trigger_label =
            Self::short_label(active_period, state.report_anchor_date, today, locale);

        let mut trigger_pill = div()
            .h(px(34.0))
            .px(px(if bordered { 10.0 } else { 8.0 }))
            .rounded(theme.radius_md())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(5.0))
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
                        .text_color(if bordered {
                            theme.text_primary
                        } else {
                            theme.text_muted
                        })
                        .child(trigger_label),
                )
                .child(app_icon(
                    AppIcon::ChevronDown,
                    IconSize::Xs,
                    IconTone::Muted,
                    theme,
                )),
        );

        let mut group = DropdownMenuGroup::new()
            .child(DropdownMenuLabel::new(t(locale, "report.period_section_label")).theme(theme));

        for period in ReportPeriod::ALL {
            let is_active = period == active_period;
            let mut item = DropdownMenuItem::new(
                format!("{id}-opt-{}", period.slug()),
                Self::period_label(period, locale),
            )
            .icon(AppIcon::Calendar)
            .uppercase(false)
            .theme(theme)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_report_period(period, cx);
                this.set_report_period_menu_open(false, cx);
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

        let mut content = DropdownMenuContent::new()
            .side(PopoverSide::Bottom)
            .align(PopoverAlign::End)
            .side_offset(6.0)
            .w(px(244.0))
            .theme(theme)
            .child(group);

        if active_period != ReportPeriod::All {
            let window_title = Self::window_label(active_period, state.report_anchor_date, locale);
            content = content
                .child(DropdownMenuSeparator::new().theme(theme))
                .child(DropdownMenuLabel::new(window_title).theme(theme))
                .child(
                    div()
                        .px(px(6.0))
                        .pt(px(2.0))
                        .pb(px(4.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            Button::new(format!("{id}-prev"))
                                .outline()
                                .size(ButtonSize::Xs)
                                .flex_1()
                                .icon_start(AppIcon::ChevronLeft)
                                .label(t(locale, "report.prev_period"))
                                .theme(theme)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.step_report_anchor(-1, cx);
                                })),
                        )
                        .child(
                            Button::new(format!("{id}-today"))
                                .outline()
                                .size(ButtonSize::Xs)
                                .label(t(locale, "report.jump_today"))
                                .theme(theme)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.reset_report_anchor_today(cx);
                                })),
                        )
                        .child(
                            Button::new(format!("{id}-next"))
                                .outline()
                                .size(ButtonSize::Xs)
                                .flex_1()
                                .icon_end(AppIcon::ChevronRight)
                                .label(t(locale, "report.next_period"))
                                .theme(theme)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.step_report_anchor(1, cx);
                                })),
                        ),
                );
        }

        DropdownMenu::new(id)
            .open(state.report_period_menu_open)
            .close_on_select(false)
            .on_open_change(cx.listener(|this, next, _, cx| {
                this.set_report_period_menu_open(*next, cx);
            }))
            .trigger(trigger)
            .content(content)
    }
}

pub struct ReportDownloadDropdown;

impl ReportDownloadDropdown {
    pub fn render(
        id: &'static str,
        state: &AppState,
        bordered: bool,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let locale = state.locale;
        let is_family = state.active_scope.is_family();

        let mut trigger_pill = div()
            .h(px(34.0))
            .px(px(if bordered { 10.0 } else { 8.0 }))
            .rounded(theme.radius_md())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(5.0))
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
                .child(app_icon(
                    AppIcon::Download,
                    IconSize::Sm,
                    if bordered {
                        IconTone::Default
                    } else {
                        IconTone::Muted
                    },
                    theme,
                ))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if bordered {
                            theme.text_primary
                        } else {
                            theme.text_muted
                        })
                        .child(t(locale, "common.download")),
                )
                .child(app_icon(
                    AppIcon::ChevronDown,
                    IconSize::Xs,
                    IconTone::Muted,
                    theme,
                )),
        );

        let group = DropdownMenuGroup::new()
            .child(DropdownMenuLabel::new(t(locale, "common.download")).theme(theme))
            .child(
                DropdownMenuItem::new(format!("{id}-pdf"), t(locale, "report.export_pdf"))
                    .icon(AppIcon::Download)
                    .uppercase(false)
                    .theme(theme)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_report_export_menu_open(false, cx);
                        this.export_report(ExportFormat::Pdf, cx);
                    })),
            )
            .child(
                DropdownMenuItem::new(format!("{id}-png"), t(locale, "report.export_png"))
                    .icon(AppIcon::Download)
                    .uppercase(false)
                    .theme(theme)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_report_export_menu_open(false, cx);
                        this.export_report(ExportFormat::Png, cx);
                    })),
            )
            .child(
                DropdownMenuItem::new(format!("{id}-csv"), t(locale, "report.export_csv"))
                    .icon(AppIcon::Download)
                    .uppercase(false)
                    .theme(theme)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_report_export_menu_open(false, cx);
                        this.export_report(ExportFormat::Csv, cx);
                    })),
            );

        let mut content = DropdownMenuContent::new()
            .side(PopoverSide::Bottom)
            .align(PopoverAlign::End)
            .side_offset(6.0)
            .w(px(220.0))
            .theme(theme)
            .child(group);

        if is_family {
            content = content
                .child(DropdownMenuSeparator::new().theme(theme))
                .child(
                    DropdownMenuItem::new(
                        format!("{id}-mothers-share"),
                        t(locale, "report.share_mothers_report"),
                    )
                    .icon(AppIcon::Share)
                    .uppercase(false)
                    .theme(theme)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_report_export_menu_open(false, cx);
                        this.set_report_share_dialog_open(true, cx);
                    })),
                );
        }

        DropdownMenu::new(id)
            .open(state.report_export_menu_open)
            .on_open_change(cx.listener(|this, next, _, cx| {
                this.set_report_export_menu_open(*next, cx);
            }))
            .trigger(trigger)
            .content(content)
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use umuryango_i18n::Locale;

    use super::ReportTimeDropdown;
    use crate::state::ReportPeriod;

    #[test]
    fn short_label_formats_current_and_past_periods_in_en_and_rw() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();

        assert_eq!(
            ReportTimeDropdown::short_label(ReportPeriod::Month, today, today, Locale::En),
            "This month"
        );
        assert_eq!(
            ReportTimeDropdown::short_label(ReportPeriod::Month, today, today, Locale::Rw),
            "Uku kwezi"
        );

        let nov = NaiveDate::from_ymd_opt(2026, 11, 15).unwrap();
        assert_eq!(
            ReportTimeDropdown::short_label(ReportPeriod::Month, nov, today, Locale::En),
            "Nov 2026"
        );

        assert_eq!(
            ReportTimeDropdown::short_label(ReportPeriod::Day, today, today, Locale::En),
            "Today"
        );
        assert_eq!(
            ReportTimeDropdown::short_label(ReportPeriod::Week, today, today, Locale::En),
            "This week"
        );
        assert_eq!(
            ReportTimeDropdown::short_label(ReportPeriod::Week, today, today, Locale::Rw),
            "Iki cyumweru"
        );
        assert_eq!(
            ReportTimeDropdown::short_label(ReportPeriod::Year, today, today, Locale::En),
            "2026"
        );
        assert_eq!(
            ReportTimeDropdown::short_label(ReportPeriod::All, today, today, Locale::En),
            "All Time"
        );
    }

    #[test]
    fn window_label_formats_full_context_for_popover_readout() {
        let anchor = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        assert_eq!(
            ReportTimeDropdown::window_label(ReportPeriod::Month, anchor, Locale::En),
            "December 2026"
        );
        assert_eq!(
            ReportTimeDropdown::window_label(ReportPeriod::Year, anchor, Locale::En),
            "2026"
        );
        assert_eq!(
            ReportTimeDropdown::window_label(ReportPeriod::Week, anchor, Locale::En),
            "Dec 07 - Dec 13 2026"
        );
    }
}
