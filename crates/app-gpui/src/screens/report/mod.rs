//! 5-tab Financial Report screen (`Day | Week | Month | Year | All`) with Personal/Family isolation
//! and PDF, PNG Image, and CSV exports.

pub mod aggregator;
mod aggregator_entities;
mod aggregator_periods;
mod charts;
pub mod exporter;
mod exporter_canvas;
mod exporter_render;
mod exporter_render_pdf;
mod sections_all;
mod sections_daily_weekly;
mod sections_month_year;
mod sections_shared;
pub mod types;

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, ElementId, FontWeight, IntoElement, ParentElement, Styled, Window, div, px,
};
use umuryango_i18n::t;

use crate::RootView;
use crate::common::{
    Badge, BadgeVariant, Button, ButtonSize, DropdownMenu, DropdownMenuContent, DropdownMenuGroup,
    DropdownMenuItem, DropdownMenuLabel, DropdownMenuSeparator, DropdownMenuTrigger, PopoverAlign,
    PopoverSide, Tabs, TabsTrigger,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::hooks::use_mobile::is_mobile as detect_mobile;
use crate::state::{AppState, ReportPeriod};
use crate::theme::SemanticTheme;

use self::exporter::ExportFormat;
use self::sections_all::render_all_tab;
use self::sections_daily_weekly::{render_day_tab, render_week_tab};
use self::sections_month_year::{render_month_tab, render_year_tab};
use self::sections_shared::render_mothers_report_dialog;
use self::types::ReportSnapshot;

pub struct ReportViewScreen;

impl ReportViewScreen {
    pub fn render(
        id: impl Into<ElementId>,
        state: &AppState,
        theme: &SemanticTheme,
        window: &Window,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let loc = state.locale;
        let is_mobile = detect_mobile(window);
        let snap = ReportSnapshot::compute(state, chrono::Utc::now());
        let pad_x = if is_mobile { 14.0 } else { 24.0 };

        let tab_bar = Tabs::new("report-period-tabs")
            .active_index(state.report_period.to_index())
            .theme(theme)
            .triggers([
                TabsTrigger::new(t(loc, "report.tab_day")).theme(theme),
                TabsTrigger::new(t(loc, "report.tab_week")).theme(theme),
                TabsTrigger::new(t(loc, "report.tab_month")).theme(theme),
                TabsTrigger::new(t(loc, "report.tab_year")).theme(theme),
                TabsTrigger::new(t(loc, "report.tab_all")).theme(theme),
            ])
            .on_change(cx.listener(|this, idx: &usize, _, cx| {
                this.set_report_period(ReportPeriod::from_index(*idx), cx);
            }));

        let scope_dropdown = render_scope_switcher(state, theme, cx);

        let period_nav = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .when(state.report_period != ReportPeriod::All, |d| {
                d.child(
                    Button::new("report-prev-period-btn")
                        .outline()
                        .size(ButtonSize::Xs)
                        .icon_start(AppIcon::ChevronLeft)
                        .label(t(loc, "report.prev_period"))
                        .theme(theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.step_report_anchor(-1, cx);
                        })),
                )
            })
            .child(
                div()
                    .px(px(10.0))
                    .py(px(5.0))
                    .bg(theme.bg_surface)
                    .border_1()
                    .border_color(theme.border_subtle)
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_primary)
                    .child(format!(
                        "{} · {}",
                        snap.window.title, snap.window.range_label
                    )),
            )
            .when(state.report_period != ReportPeriod::All, |d| {
                d.child(
                    Button::new("report-next-period-btn")
                        .outline()
                        .size(ButtonSize::Xs)
                        .icon_end(AppIcon::ChevronRight)
                        .label(t(loc, "report.next_period"))
                        .theme(theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.step_report_anchor(1, cx);
                        })),
                )
                .child(
                    Button::new("report-today-btn")
                        .outline()
                        .size(ButtonSize::Xs)
                        .label(t(loc, "report.jump_today"))
                        .theme(theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.reset_report_anchor_today(cx);
                        })),
                )
            });

        let export_actions = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(
                Button::new("report-export-pdf-btn")
                    .size(ButtonSize::Xs)
                    .icon_start(AppIcon::Download)
                    .label(t(loc, "report.export_pdf"))
                    .theme(theme)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.export_report(ExportFormat::Pdf, cx);
                    })),
            )
            .child(
                Button::new("report-export-png-btn")
                    .outline()
                    .size(ButtonSize::Xs)
                    .icon_start(AppIcon::Download)
                    .label(t(loc, "report.export_png"))
                    .theme(theme)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.export_report(ExportFormat::Png, cx);
                    })),
            )
            .child(
                Button::new("report-export-csv-btn")
                    .outline()
                    .size(ButtonSize::Xs)
                    .icon_start(AppIcon::Download)
                    .label(t(loc, "report.export_csv"))
                    .theme(theme)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.export_report(ExportFormat::Csv, cx);
                    })),
            )
            .when(snap.is_family, |d| {
                d.child(
                    Button::new("report-mothers-share-btn")
                        .size(ButtonSize::Xs)
                        .icon_start(AppIcon::Share)
                        .label(t(loc, "report.share_mothers_report"))
                        .bg(theme.income_color)
                        .theme(theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_report_share_dialog_open(true, cx);
                        })),
                )
            });

        let body = match state.report_period {
            ReportPeriod::Day => render_day_tab(&snap, is_mobile, theme).into_any_element(),
            ReportPeriod::Week => render_week_tab(&snap, is_mobile, theme, cx).into_any_element(),
            ReportPeriod::Month => {
                render_month_tab(&snap, state.report_category_kind, is_mobile, theme, cx)
                    .into_any_element()
            }
            ReportPeriod::Year => {
                render_year_tab(&snap, state.report_category_kind, is_mobile, theme, cx)
                    .into_any_element()
            }
            ReportPeriod::All => render_all_tab(
                &snap,
                state.report_include_tx_appendix,
                is_mobile,
                theme,
                cx,
            )
            .into_any_element(),
        };

        div()
            .id(id)
            .relative()
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .pt(px(if is_mobile { 14.0 } else { 20.0 }))
            .pb(px(28.0) + state.safe_area.total_bottom_px())
            .pl(px(pad_x) + state.safe_area.left_px())
            .pr(px(pad_x) + state.safe_area.right_px())
            .bg(theme.bg_canvas)
            .font_family(theme.font_family)
            .flex()
            .flex_col()
            .gap(px(16.0))
            // Top Header Shell
            .child(
                div()
                    .w_full()
                    .p(px(if is_mobile { 12.0 } else { 16.0 }))
                    .bg(theme.bg_surface)
                    .border_1()
                    .border_color(theme.border_subtle)
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(app_icon(
                                                AppIcon::Reports,
                                                IconSize::Md,
                                                IconTone::AccentPrimary,
                                                theme,
                                            ))
                                            .child(
                                                div()
                                                    .text_xl()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(theme.text_primary)
                                                    .child(t(loc, "report.title")),
                                            )
                                            .child(
                                                Badge::new(if snap.is_family {
                                                    t(loc, "report.family_scope_title")
                                                } else {
                                                    t(loc, "report.personal_scope_title")
                                                })
                                                .variant(BadgeVariant::Outline)
                                                .theme(theme),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.text_muted)
                                            .child(t(loc, "report.subtitle")),
                                    ),
                            )
                            .child(scope_dropdown),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(tab_bar)
                            .child(export_actions),
                    )
                    .child(period_nav),
            )
            .child(body)
            .when(state.report_share_dialog_open, |d| {
                d.child(render_mothers_report_dialog(state, theme, cx))
            })
    }
}

fn render_scope_switcher(
    state: &AppState,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = state.locale;
    let is_family = state.active_scope.is_family();
    let active_family_id = state.active_scope.family_id();

    let current_label = if is_family {
        state
            .active_family_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| t(loc, "report.family_scope_title"))
    } else {
        t(loc, "report.personal_scope_title")
    };

    let trigger = DropdownMenuTrigger::new("report-scope-trigger").child(
        div()
            .h(px(34.0))
            .px(px(12.0))
            .bg(theme.bg_canvas)
            .border_1()
            .border_color(theme.border_subtle)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .cursor_pointer()
            .hover(|s| s.bg(theme.bg_surface))
            .child(app_icon(
                if is_family {
                    AppIcon::FamilyLedger
                } else {
                    AppIcon::PersonalWallet
                },
                IconSize::Sm,
                IconTone::AccentPrimary,
                theme,
            ))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_primary)
                    .child(current_label),
            )
            .child(app_icon(
                AppIcon::ChevronDown,
                IconSize::Xs,
                IconTone::Muted,
                theme,
            )),
    );

    let mut personal_item =
        DropdownMenuItem::new("report-scope-personal", t(loc, "report.switch_to_personal"))
            .icon(AppIcon::PersonalWallet)
            .uppercase(false)
            .theme(theme)
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.report_scope_menu_open = false;
                this.switch_to_personal_scope(cx);
            }));
    if !is_family {
        personal_item = personal_item.child(div().ml_auto().child(app_icon(
            AppIcon::Check,
            IconSize::Xs,
            IconTone::AccentPrimary,
            theme,
        )));
    }

    let mut group = DropdownMenuGroup::new()
        .child(DropdownMenuLabel::new(t(loc, "report.scope_switcher_label")).theme(theme))
        .child(personal_item);

    for fam in &state.families {
        let fid = fam.id;
        let selected = active_family_id == Some(fid);
        let mut item = DropdownMenuItem::new(format!("report-scope-fam-{fid}"), fam.name.clone())
            .icon(AppIcon::FamilyLedger)
            .uppercase(false)
            .theme(theme)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.state.report_scope_menu_open = false;
                this.switch_to_family_by_id(fid, cx);
            }));
        if selected {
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
        .w(px(250.0))
        .theme(theme)
        .child(group)
        .child(DropdownMenuSeparator::new().theme(theme))
        .child(
            DropdownMenuItem::new("report-scope-setup", t(loc, "members.setup_family_btn"))
                .icon(AppIcon::Add)
                .uppercase(false)
                .theme(theme)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.state.report_scope_menu_open = false;
                    this.open_family_settings(cx);
                })),
        );

    DropdownMenu::new("report-scope-dropdown")
        .open(state.report_scope_menu_open)
        .on_open_change(cx.listener(|this, next: &bool, _, cx| {
            this.set_report_scope_menu_open(*next, cx);
        }))
        .trigger(trigger)
        .content(content)
}
