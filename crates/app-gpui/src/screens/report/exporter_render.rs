//! Renderers for high-DPI PNG summary cards and UTF-8 CSV exports.

use std::fmt::Write as _;

use umuryango_core_domain::models::TransactionType;
use umuryango_i18n::{t, t_args};

use crate::screens::dashboard::formatters::format_rwf;
use crate::state::ReportPeriod;

use super::exporter_canvas::{PixelCanvas, truncate_chars};
use super::types::{CashflowBucket, CategorySlice, ReportSnapshot};

// Brand palette (10-color Familion red primary + high-contrast neutrals)
const RGBA_BG: [u8; 4] = [245, 243, 244, 255]; // #f5f3f4
const RGBA_SURFACE: [u8; 4] = [255, 255, 255, 255]; // #ffffff
const RGBA_DARK: [u8; 4] = [11, 9, 10, 255]; // #0b090a
const RGBA_TEXT_MUTED: [u8; 4] = [115, 115, 115, 255];
const RGBA_BORDER: [u8; 4] = [211, 211, 211, 255]; // #d3d3d3
const RGBA_RED: [u8; 4] = [186, 24, 27, 255]; // #ba181b
const RGBA_RED_DEEP: [u8; 4] = [102, 7, 8, 255]; // #660708
const RGBA_TEAL: [u8; 4] = [42, 157, 143, 255]; // #2a9d8f
const RGBA_AMBER_BG: [u8; 4] = [254, 243, 199, 255];
const RGBA_AMBER_BORDER: [u8; 4] = [217, 119, 6, 255];
const RGBA_WHITE: [u8; 4] = [255, 255, 255, 255];

pub(super) fn active_bars(snap: &ReportSnapshot) -> (&'static str, &[CashflowBucket]) {
    match snap.window.period {
        ReportPeriod::Week => ("report.mon_sun_cashflow_title", &snap.week.mon_sun_bars),
        ReportPeriod::Year => ("report.twelve_month_trend_title", &snap.year.month_bars),
        _ => ("report.week_1_4_cashflow_title", &snap.month.week_bars),
    }
}

pub(super) fn active_categories(snap: &ReportSnapshot) -> &[CategorySlice] {
    match snap.window.period {
        ReportPeriod::Week => &snap.week.top_categories,
        ReportPeriod::Year => &snap.year.expense_categories,
        _ => &snap.month.expense_categories,
    }
}

/// Renders a sharp `0px` 1200x1600 RGBA PNG summary snapshot ready for WhatsApp or archive saving.
pub fn render_report_png(snap: &ReportSnapshot) -> Result<Vec<u8>, String> {
    let loc = snap.locale;
    let mut c = PixelCanvas::new(1200, 1600, RGBA_BG);

    // Top sharp header bar
    c.fill_rect(0, 0, 1200, 132, RGBA_DARK);
    c.fill_rect(0, 126, 1200, 6, RGBA_RED);
    c.draw_text(44, 30, "FAMILION", 4, RGBA_WHITE);
    c.draw_text(44, 72, &truncate_chars(&snap.scope_title, 48), 2, RGBA_RED);
    c.draw_text(
        44,
        98,
        &truncate_chars(&snap.window.title, 48),
        2,
        RGBA_BORDER,
    );

    let scope_badge = if snap.is_family {
        t(loc, "report.family_scope_title")
    } else {
        t(loc, "report.personal_scope_title")
    };
    c.fill_rect(820, 28, 336, 36, RGBA_RED);
    c.draw_text_right(1140, 39, &truncate_chars(&scope_badge, 24), 2, RGBA_WHITE);
    let gen_str = t_args(
        loc,
        "report.generated_at",
        &[(
            "date",
            &snap.generated_at.format("%Y-%m-%d %H:%M").to_string(),
        )],
    );
    c.draw_text_right(1156, 86, &truncate_chars(&gen_str, 38), 2, RGBA_BORDER);

    // Isolation / Audit Notice strip
    let notice = if snap.is_family {
        t(loc, "report.family_audit_notice")
    } else {
        t(loc, "report.personal_isolation_notice")
    };
    c.fill_rect(44, 152, 1112, 42, RGBA_SURFACE);
    c.stroke_rect(44, 152, 1112, 42, 2, RGBA_BORDER);
    c.fill_rect(44, 152, 8, 42, RGBA_RED_DEEP);
    c.draw_text(68, 166, &truncate_chars(&notice, 86), 2, RGBA_DARK);

    // 4 KPI Boxes
    let kpis = [
        (
            t(loc, "report.opening_balance"),
            format_rwf(snap.metrics.opening_balance),
            RGBA_DARK,
        ),
        (
            t(loc, "report.external_income"),
            format_rwf(snap.metrics.external_income),
            RGBA_TEAL,
        ),
        (
            t(loc, "report.expenses"),
            format_rwf(snap.metrics.expenses),
            RGBA_RED,
        ),
        (
            t(loc, "report.closing_balance"),
            format_rwf(snap.metrics.closing_balance),
            RGBA_DARK,
        ),
    ];
    for (idx, (label, val, color)) in kpis.iter().enumerate() {
        let bx = 44 + (idx as i32) * 282;
        c.fill_rect(bx, 214, 266, 110, RGBA_SURFACE);
        c.stroke_rect(bx, 214, 266, 110, 2, RGBA_BORDER);
        c.fill_rect(bx, 214, 266, 6, *color);
        c.draw_text(bx + 16, 236, &truncate_chars(label, 20), 2, RGBA_TEXT_MUTED);
        c.draw_text(bx + 16, 276, &truncate_chars(val, 20), 2, *color);
    }

    // Net Cash Flow & Savings Rate Strip
    c.fill_rect(44, 342, 548, 76, RGBA_SURFACE);
    c.stroke_rect(44, 342, 548, 76, 2, RGBA_BORDER);
    c.draw_text(
        62,
        356,
        &truncate_chars(&t(loc, "report.net_cash_flow"), 26),
        2,
        RGBA_TEXT_MUTED,
    );
    let net_color = if snap.metrics.net_cash_flow.is_sign_negative() {
        RGBA_RED
    } else {
        RGBA_TEAL
    };
    c.draw_text(
        62,
        384,
        &format_rwf(snap.metrics.net_cash_flow),
        3,
        net_color,
    );

    c.fill_rect(608, 342, 548, 76, RGBA_SURFACE);
    c.stroke_rect(608, 342, 548, 76, 2, RGBA_BORDER);
    c.draw_text(
        626,
        356,
        &truncate_chars(&t(loc, "report.savings_rate"), 26),
        2,
        RGBA_TEXT_MUTED,
    );
    c.draw_text(
        626,
        384,
        &format!("{:.1}%", snap.metrics.savings_rate_pct),
        3,
        RGBA_DARK,
    );

    // Money Velocity 4-column Strip
    c.fill_rect(44, 436, 1112, 128, RGBA_SURFACE);
    c.stroke_rect(44, 436, 1112, 128, 2, RGBA_BORDER);
    c.draw_text(
        62,
        452,
        &truncate_chars(&t(loc, "report.money_velocity_title"), 42),
        2,
        RGBA_DARK,
    );
    let velocities = [
        (
            t(loc, "report.velocity_per_day"),
            snap.metrics.income_velocity.per_day,
            snap.metrics.expense_velocity.per_day,
        ),
        (
            t(loc, "report.velocity_per_week"),
            snap.metrics.income_velocity.per_week,
            snap.metrics.expense_velocity.per_week,
        ),
        (
            t(loc, "report.velocity_per_month"),
            snap.metrics.income_velocity.per_month,
            snap.metrics.expense_velocity.per_month,
        ),
        (
            t(loc, "report.velocity_per_year"),
            snap.metrics.income_velocity.per_year,
            snap.metrics.expense_velocity.per_year,
        ),
    ];
    for (idx, (lbl, inc, exp)) in velocities.iter().enumerate() {
        let vx = 62 + (idx as i32) * 272;
        c.draw_text(vx, 482, &truncate_chars(lbl, 18), 2, RGBA_TEXT_MUTED);
        c.draw_text(vx, 508, &format!("+{}", format_rwf(*inc)), 2, RGBA_TEAL);
        c.draw_text(vx, 532, &format!("-{}", format_rwf(*exp)), 2, RGBA_RED);
    }

    // Cashflow Mini Bar Chart (Left) & Top Categories (Right)
    let (chart_title_key, bars) = active_bars(snap);
    c.fill_rect(44, 584, 548, 348, RGBA_SURFACE);
    c.stroke_rect(44, 584, 548, 348, 2, RGBA_BORDER);
    c.draw_text(
        62,
        602,
        &truncate_chars(&t(loc, chart_title_key), 36),
        2,
        RGBA_DARK,
    );

    let plot_x = 64;
    let plot_y = 644;
    let plot_w = 508;
    let plot_h = 228;
    c.fill_rect(plot_x, plot_y, plot_w, plot_h, RGBA_BG);
    if !bars.is_empty() {
        let slot_w = (plot_w / (bars.len() as i32)).max(24);
        let bar_w = ((slot_w - 10) / 2).clamp(6, 22);
        for (idx, b) in bars.iter().enumerate() {
            let bx = plot_x + (idx as i32) * slot_w + 6;
            let in_h = ((b.inflow_ratio * (plot_h as f32 - 20.0)) as i32).max(4);
            let out_h = ((b.outflow_ratio * (plot_h as f32 - 20.0)) as i32).max(4);
            let inc_col = if b.has_inflow { RGBA_TEAL } else { RGBA_BORDER };
            let exp_col = if b.has_outflow { RGBA_RED } else { RGBA_BORDER };
            c.fill_rect(bx, plot_y + plot_h - in_h, bar_w, in_h, inc_col);
            c.fill_rect(
                bx + bar_w + 3,
                plot_y + plot_h - out_h,
                bar_w,
                out_h,
                exp_col,
            );
            c.draw_text(
                bx,
                plot_y + plot_h + 12,
                &truncate_chars(&b.label, 5),
                2,
                RGBA_TEXT_MUTED,
            );
        }
    }

    // Top Spending Categories (Right)
    let cats = active_categories(snap);
    c.fill_rect(608, 584, 548, 348, RGBA_SURFACE);
    c.stroke_rect(608, 584, 548, 348, 2, RGBA_BORDER);
    c.draw_text(
        626,
        602,
        &truncate_chars(&t(loc, "report.expenses_by_category"), 36),
        2,
        RGBA_DARK,
    );
    for (idx, cat) in cats.iter().take(5).enumerate() {
        let cy = 644 + (idx as i32) * 54;
        c.draw_text(626, cy, &truncate_chars(&cat.name, 22), 2, RGBA_DARK);
        c.draw_text_right(
            1138,
            cy,
            &format!("{} ({}%)", format_rwf(cat.amount), cat.share_pct),
            2,
            RGBA_TEXT_MUTED,
        );
        c.fill_rect(626, cy + 24, 512, 12, RGBA_BG);
        let fill_w = (cat.share_pct.clamp(0, 100) * 512) / 100;
        c.fill_rect(626, cy + 24, fill_w.max(4), 12, RGBA_RED);
    }

    // Wallets / Custody Breakdown + Handover Audit or Net Worth
    c.fill_rect(44, 952, 1112, 360, RGBA_SURFACE);
    c.stroke_rect(44, 952, 1112, 360, 2, RGBA_BORDER);
    let wallet_heading = if snap.is_family {
        t(loc, "report.custody_who_holds_what")
    } else {
        t(loc, "report.personal_wallets_breakdown")
    };
    c.draw_text(62, 972, &truncate_chars(&wallet_heading, 48), 2, RGBA_DARK);
    for (idx, w) in snap.wallets.iter().take(7).enumerate() {
        let wy = 1012 + (idx as i32) * 40;
        let line = if snap.is_family {
            format!("{} [{}]", w.name, w.custodian_name)
        } else {
            format!("{} ({})", w.name, w.channel_label)
        };
        c.draw_text(62, wy, &truncate_chars(&line, 44), 2, RGBA_DARK);
        c.draw_text_right(1136, wy, &format_rwf(w.balance), 2, RGBA_TEAL);
        c.fill_rect(62, wy + 24, 1074, 1, RGBA_BORDER);
    }

    // Yellow Audit Box / Net Worth Card at bottom
    if snap.metrics.handover_count > 0 || snap.is_family {
        c.fill_rect(44, 1332, 1112, 140, RGBA_AMBER_BG);
        c.stroke_rect(44, 1332, 1112, 140, 2, RGBA_AMBER_BORDER);
        c.fill_rect(44, 1332, 8, 140, RGBA_AMBER_BORDER);
        c.draw_text(
            68,
            1352,
            &truncate_chars(&t(loc, "report.handover_audit_title"), 48),
            2,
            RGBA_DARK,
        );
        c.draw_text(
            68,
            1384,
            &truncate_chars(&t(loc, "report.handover_audit_desc"), 80),
            2,
            RGBA_TEXT_MUTED,
        );
        c.draw_text(
            68,
            1422,
            &format!(
                "{}: {} ({})",
                t(loc, "report.handover_audit_total"),
                format_rwf(snap.metrics.handover_audit_total),
                t_args(
                    loc,
                    "report.handover_count_label",
                    &[("count", &snap.metrics.handover_count.to_string())]
                )
            ),
            2,
            RGBA_DARK,
        );
    } else {
        c.fill_rect(44, 1332, 1112, 140, RGBA_SURFACE);
        c.stroke_rect(44, 1332, 1112, 140, 2, RGBA_BORDER);
        c.draw_text(
            68,
            1354,
            &truncate_chars(&t(loc, "report.true_net_worth_title"), 48),
            2,
            RGBA_DARK,
        );
        c.draw_text(
            68,
            1384,
            &truncate_chars(&t(loc, "report.net_worth_formula"), 80),
            2,
            RGBA_TEXT_MUTED,
        );
        c.draw_text(68, 1422, &format_rwf(snap.all.true_net_worth), 3, RGBA_TEAL);
    }

    // Footer
    c.fill_rect(0, 1540, 1200, 60, RGBA_DARK);
    c.draw_text(
        44,
        1562,
        &truncate_chars(&t(loc, "report.footer_tagline"), 60),
        2,
        RGBA_BORDER,
    );

    c.encode_png()
}

/// Renders UTF-8 CSV containing period summary metrics, wallets/custody, categories, and filtered transactions.
pub fn render_report_csv(snap: &ReportSnapshot) -> Vec<u8> {
    let mut csv = String::with_capacity(4096);
    let _ = writeln!(csv, "SECTION,KEY,VALUE,NOTES");
    let _ = writeln!(
        csv,
        "SUMMARY,Scope,{},{}",
        csv_escape(&snap.scope_title),
        if snap.is_family { "FAMILY" } else { "PERSONAL" }
    );
    let _ = writeln!(
        csv,
        "SUMMARY,Period,{},{}",
        csv_escape(&snap.window.title),
        csv_escape(&snap.window.range_label)
    );
    let _ = writeln!(
        csv,
        "SUMMARY,OpeningBalance,{},RWF",
        snap.metrics.opening_balance
    );
    let _ = writeln!(
        csv,
        "SUMMARY,ExternalIncome,{},RWF",
        snap.metrics.external_income
    );
    let _ = writeln!(csv, "SUMMARY,Expenses,{},RWF", snap.metrics.expenses);
    let _ = writeln!(
        csv,
        "SUMMARY,NetCashFlow,{},RWF",
        snap.metrics.net_cash_flow
    );
    let _ = writeln!(
        csv,
        "SUMMARY,ClosingBalance,{},RWF",
        snap.metrics.closing_balance
    );
    let _ = writeln!(
        csv,
        "SUMMARY,SavingsRatePct,{:.1}%",
        snap.metrics.savings_rate_pct
    );
    let _ = writeln!(
        csv,
        "SUMMARY,HandoverAuditVolume,{},Excluded from income and expense",
        snap.metrics.handover_audit_total
    );
    let _ = writeln!(csv, "SUMMARY,TrueNetWorth,{},RWF", snap.all.true_net_worth);

    let _ = writeln!(csv);
    let _ = writeln!(
        csv,
        "WALLET_NAME,CHANNEL,CUSTODIAN,BALANCE_RWF,PERIOD_IN,PERIOD_OUT"
    );
    for w in &snap.wallets {
        let _ = writeln!(
            csv,
            "{},{},{},{},{},{}",
            csv_escape(&w.name),
            csv_escape(&w.channel_label),
            csv_escape(&w.custodian_name),
            w.balance,
            w.period_in,
            w.period_out
        );
    }

    let _ = writeln!(csv);
    let _ = writeln!(
        csv,
        "DATE,TIME,TYPE,CATEGORY,DESCRIPTION,WALLET,DEST_WALLET,ACTOR,AMOUNT_RWF"
    );
    for row in &snap.period_transactions {
        let tx_type = match row.tx_type {
            TransactionType::Income => "INCOME",
            TransactionType::Expense => "EXPENSE",
            TransactionType::Handover => "HANDOVER_AUDIT",
        };
        let _ = writeln!(
            csv,
            "{},{},{},{},{},{},{},{},{}",
            row.tx_date.format("%Y-%m-%d"),
            row.time_label,
            tx_type,
            csv_escape(&row.category),
            csv_escape(&row.description),
            csv_escape(&row.wallet_name),
            csv_escape(row.destination_wallet_name.as_deref().unwrap_or("")),
            csv_escape(&row.actor_name),
            row.amount
        );
    }

    csv.into_bytes()
}

fn csv_escape(val: &str) -> String {
    let needs_quotes =
        val.contains(',') || val.contains('"') || val.contains('\n') || val.contains('\r');
    if needs_quotes {
        format!("\"{}\"", val.replace('"', "\"\""))
    } else {
        val.to_string()
    }
}
