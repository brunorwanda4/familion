//! Report screen state mutations, period stepping, and native PDF/PNG/CSV export handlers for `RootView`.

use chrono::Utc;
use gpui_kit::Context;
use umuryango_core_domain::models::CategoryKind;
use umuryango_i18n::t_args;

use crate::RootView;
use crate::screens::report::aggregator::shift_anchor_date;
use crate::screens::report::exporter::{ExportFormat, write_report_export};
use crate::screens::report::types::ReportSnapshot;
use crate::state::ReportPeriod;

impl RootView {
    pub fn set_report_period(&mut self, period: ReportPeriod, cx: &mut Context<Self>) {
        if self.state.report_period != period {
            self.state.report_period = period;
            cx.notify();
        }
    }

    pub fn step_report_anchor(&mut self, delta: i32, cx: &mut Context<Self>) {
        self.state.report_anchor_date = shift_anchor_date(
            self.state.report_period,
            self.state.report_anchor_date,
            delta,
        );
        cx.notify();
    }

    pub fn reset_report_anchor_today(&mut self, cx: &mut Context<Self>) {
        self.state.report_anchor_date = Utc::now().date_naive();
        cx.notify();
    }

    pub fn set_report_category_kind(&mut self, kind: CategoryKind, cx: &mut Context<Self>) {
        if self.state.report_category_kind != kind {
            self.state.report_category_kind = kind;
            cx.notify();
        }
    }

    pub fn set_report_include_tx_appendix(&mut self, include: bool, cx: &mut Context<Self>) {
        if self.state.report_include_tx_appendix != include {
            self.state.report_include_tx_appendix = include;
            cx.notify();
        }
    }

    pub fn set_report_period_menu_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.state.report_period_menu_open != open {
            self.state.report_period_menu_open = open;
            if open {
                self.state.report_export_menu_open = false;
            }
            cx.notify();
        }
    }

    pub fn set_report_export_menu_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.state.report_export_menu_open != open {
            self.state.report_export_menu_open = open;
            if open {
                self.state.report_period_menu_open = false;
            }
            cx.notify();
        }
    }

    pub fn set_report_share_dialog_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.state.report_share_dialog_open != open {
            self.state.report_share_dialog_open = open;
            cx.notify();
        }
    }

    pub fn export_report(&mut self, fmt: ExportFormat, cx: &mut Context<Self>) {
        let now = Utc::now();
        let locale = self.state.locale;
        let include_appendix = self.state.report_include_tx_appendix;

        #[cfg(not(target_arch = "wasm32"))]
        let snap = if let Some(db) = &self.db {
            if let Ok(locked) = db.lock() {
                ReportSnapshot::compute_with_db(&self.state, &locked, now)
            } else {
                ReportSnapshot::compute(&self.state, now)
            }
        } else {
            ReportSnapshot::compute(&self.state, now)
        };

        #[cfg(target_arch = "wasm32")]
        let snap = ReportSnapshot::compute(&self.state, now);

        match write_report_export(&snap, fmt, include_appendix) {
            Ok(path) => {
                let path_str = path.display().to_string();
                self.state.report_last_export_path = Some(path_str.clone());
                self.state.set_toast(
                    t_args(
                        locale,
                        "report.export_saved",
                        &[("format", fmt.label()), ("path", &path_str)],
                    ),
                    false,
                );
            }
            Err(err) => {
                self.state.set_toast(
                    t_args(locale, "report.export_failed", &[("error", &err)]),
                    true,
                );
            }
        }
        cx.notify();
    }
}
