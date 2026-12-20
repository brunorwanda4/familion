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
pub mod nav_controls;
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
use crate::hooks::use_mobile::is_mobile as detect_mobile;
use crate::state::{AppState, ReportPeriod};
use crate::theme::SemanticTheme;

use self::nav_controls::ReportNavControls;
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
        let is_mobile = detect_mobile(window);
        let snap = ReportSnapshot::compute(state, chrono::Utc::now());
        let pad_x = if is_mobile { 14.0 } else { 24.0 };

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
            .when(!is_mobile, |d| {
                d.child(Self::render_desktop_header(
                    state,
                    snap.is_family,
                    theme,
                    cx,
                ))
            })
            .child(body)
            .when(state.report_share_dialog_open, |d| {
                d.child(render_mothers_report_dialog(state, theme, cx))
            })
    }

    fn render_desktop_header(
        state: &AppState,
        is_family: bool,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let loc = state.locale;
        div()
            .w_full()
            .flex()
            .flex_row()
            .flex_wrap()
            .justify_between()
            .items_center()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_primary)
                            .child(t(loc, "report.title")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(t(loc, "report.subtitle")),
                    ),
            )
            .child(ReportNavControls::render_desktop_actions(
                state, is_family, theme, cx,
            ))
    }
}
