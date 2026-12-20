//! Printable 0px A4 PDF report renderer (2-page summary by default + optional multi-page appendix).

use umuryango_core_domain::models::{LoanDirection, TransactionType};
use umuryango_i18n::{t, t_args};

use crate::screens::dashboard::formatters::{format_rwf, format_signed_rwf};

use super::exporter_canvas::{PdfBuilder, truncate_chars};
use super::exporter_render::{active_bars, active_categories};
use super::types::ReportSnapshot;

const PDF_DARK: (f32, f32, f32) = (0.043, 0.035, 0.039);
const PDF_MUTED: (f32, f32, f32) = (0.45, 0.45, 0.45);
const PDF_BORDER: (f32, f32, f32) = (0.83, 0.83, 0.83);
const PDF_SURFACE: (f32, f32, f32) = (0.96, 0.95, 0.96);
const PDF_RED: (f32, f32, f32) = (0.729, 0.094, 0.106);
const PDF_TEAL: (f32, f32, f32) = (0.165, 0.616, 0.561);
const PDF_AMBER_BG: (f32, f32, f32) = (0.996, 0.953, 0.780);
const PDF_AMBER_LINE: (f32, f32, f32) = (0.851, 0.467, 0.024);
const PDF_WHITE: (f32, f32, f32) = (1.0, 1.0, 1.0);

/// Renders a crisp `0px` A4 PDF statement (2-page summary by default, or multi-page ledger book if `include_appendix`).
pub fn render_report_pdf(snap: &ReportSnapshot, include_appendix: bool) -> Vec<u8> {
    let loc = snap.locale;
    let mut pdf = PdfBuilder::new_a4();
    let total_pages_est = if include_appendix {
        2 + snap.period_transactions.len().div_ceil(36).max(1)
    } else {
        2
    };

    // === PAGE 1: Executive Summary, Velocity, Cashflow & Categories ===
    draw_pdf_header(&mut pdf, snap, false);

    let notice = if snap.is_family {
        t(loc, "report.family_audit_notice")
    } else {
        t(loc, "report.personal_isolation_notice")
    };
    pdf.fill_rect(36.0, 104.0, 523.0, 24.0, PDF_SURFACE);
    pdf.stroke_rect(36.0, 104.0, 523.0, 24.0, 0.75, PDF_BORDER);
    pdf.fill_rect(36.0, 104.0, 4.0, 24.0, PDF_RED);
    pdf.text(
        46.0,
        120.0,
        8.5,
        false,
        PDF_DARK,
        &truncate_chars(&notice, 88),
    );

    // 4 KPI Cards
    let kpis = [
        (
            t(loc, "report.opening_balance"),
            format_rwf(snap.metrics.opening_balance),
            PDF_DARK,
        ),
        (
            t(loc, "report.external_income"),
            format_rwf(snap.metrics.external_income),
            PDF_TEAL,
        ),
        (
            t(loc, "report.expenses"),
            format_rwf(snap.metrics.expenses),
            PDF_RED,
        ),
        (
            t(loc, "report.closing_balance"),
            format_rwf(snap.metrics.closing_balance),
            PDF_DARK,
        ),
    ];
    for (idx, (lbl, val, col)) in kpis.iter().enumerate() {
        let bx = 36.0 + (idx as f32) * 133.0;
        pdf.fill_rect(bx, 138.0, 124.0, 52.0, PDF_WHITE);
        pdf.stroke_rect(bx, 138.0, 124.0, 52.0, 0.75, PDF_BORDER);
        pdf.fill_rect(bx, 138.0, 124.0, 3.0, *col);
        pdf.text(
            bx + 8.0,
            154.0,
            7.5,
            false,
            PDF_MUTED,
            &truncate_chars(lbl, 20),
        );
        pdf.text(bx + 8.0, 176.0, 10.0, true, *col, &truncate_chars(val, 18));
    }

    // Net flow + savings rate bar
    pdf.fill_rect(36.0, 200.0, 523.0, 28.0, PDF_WHITE);
    pdf.stroke_rect(36.0, 200.0, 523.0, 28.0, 0.75, PDF_BORDER);
    pdf.text(
        46.0,
        218.0,
        9.5,
        true,
        PDF_DARK,
        &format!(
            "{}: {}   |   {}: {:.1}%",
            t(loc, "report.net_cash_flow"),
            format_rwf(snap.metrics.net_cash_flow),
            t(loc, "report.savings_rate"),
            snap.metrics.savings_rate_pct
        ),
    );

    // Money Velocity Matrix
    let mut y = 246.0;
    pdf.text(
        36.0,
        y,
        10.5,
        true,
        PDF_DARK,
        &t(loc, "report.money_velocity_title"),
    );
    y += 8.0;
    pdf.fill_rect(36.0, y, 523.0, 58.0, PDF_SURFACE);
    pdf.stroke_rect(36.0, y, 523.0, 58.0, 0.75, PDF_BORDER);
    let vcols = [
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
    for (idx, (lbl, inc, exp)) in vcols.iter().enumerate() {
        let vx = 46.0 + (idx as f32) * 129.0;
        pdf.text(vx, y + 16.0, 8.0, true, PDF_MUTED, &truncate_chars(lbl, 16));
        pdf.text(
            vx,
            y + 32.0,
            8.5,
            false,
            PDF_TEAL,
            &format!("+{}", format_rwf(*inc)),
        );
        pdf.text(
            vx,
            y + 48.0,
            8.5,
            false,
            PDF_RED,
            &format!("-{}", format_rwf(*exp)),
        );
    }

    // Period Cashflow Table
    y += 80.0;
    let (bars_key, bars) = active_bars(snap);
    pdf.text(36.0, y, 10.5, true, PDF_DARK, &t(loc, bars_key));
    y += 10.0;
    for b in bars.iter().take(12) {
        pdf.stroke_rect(36.0, y, 523.0, 18.0, 0.5, PDF_BORDER);
        pdf.text(
            44.0,
            y + 12.0,
            8.5,
            true,
            PDF_DARK,
            &truncate_chars(&b.label, 14),
        );
        pdf.text(
            170.0,
            y + 12.0,
            8.5,
            false,
            PDF_TEAL,
            &format!("+{}", format_rwf(b.income)),
        );
        pdf.text(
            340.0,
            y + 12.0,
            8.5,
            false,
            PDF_RED,
            &format!("-{}", format_rwf(b.expense)),
        );
        pdf.text_right(
            550.0,
            y + 12.0,
            8.5,
            false,
            PDF_DARK,
            &format_rwf(b.income - b.expense),
        );
        y += 18.0;
    }

    // Categories Section
    y += 20.0;
    pdf.text(
        36.0,
        y,
        10.5,
        true,
        PDF_DARK,
        &t(loc, "report.expenses_by_category"),
    );
    y += 10.0;
    let cats = active_categories(snap);
    if cats.is_empty() {
        pdf.text(
            36.0,
            y + 12.0,
            8.5,
            false,
            PDF_MUTED,
            &t(loc, "report.no_categories_in_period"),
        );
    } else {
        for cat in cats.iter().take(6) {
            pdf.stroke_rect(36.0, y, 523.0, 18.0, 0.5, PDF_BORDER);
            pdf.text(
                44.0,
                y + 12.0,
                8.5,
                false,
                PDF_DARK,
                &truncate_chars(&cat.name, 34),
            );
            pdf.text_right(
                460.0,
                y + 12.0,
                8.5,
                false,
                PDF_DARK,
                &format_rwf(cat.amount),
            );
            pdf.text_right(
                550.0,
                y + 12.0,
                8.5,
                true,
                PDF_MUTED,
                &format!("{}%", cat.share_pct),
            );
            y += 18.0;
        }
    }
    draw_pdf_footer(&mut pdf, snap, 1, total_pages_est);

    // === PAGE 2: Wallets / Custody, Handovers Audit, Loans, Recurring & Projects ===
    pdf.next_page();
    draw_pdf_header(&mut pdf, snap, false);
    let mut y2 = 108.0;

    let wallets_title = if snap.is_family {
        t(loc, "report.custody_who_holds_what")
    } else {
        t(loc, "report.personal_wallets_breakdown")
    };
    pdf.text(36.0, y2, 10.5, true, PDF_DARK, &wallets_title);
    y2 += 10.0;
    for w in snap.wallets.iter().take(10) {
        pdf.stroke_rect(36.0, y2, 523.0, 18.0, 0.5, PDF_BORDER);
        pdf.text(
            44.0,
            y2 + 12.0,
            8.5,
            true,
            PDF_DARK,
            &truncate_chars(&w.name, 26),
        );
        pdf.text(
            230.0,
            y2 + 12.0,
            8.5,
            false,
            PDF_MUTED,
            &truncate_chars(&w.custodian_name, 24),
        );
        pdf.text_right(
            550.0,
            y2 + 12.0,
            8.5,
            true,
            PDF_TEAL,
            &format_rwf(w.balance),
        );
        y2 += 18.0;
    }

    y2 += 18.0;
    pdf.fill_rect(36.0, y2, 523.0, 42.0, PDF_AMBER_BG);
    pdf.stroke_rect(36.0, y2, 523.0, 42.0, 0.75, PDF_AMBER_LINE);
    pdf.text(
        46.0,
        y2 + 15.0,
        9.0,
        true,
        PDF_DARK,
        &t(loc, "report.handover_audit_title"),
    );
    pdf.text(
        46.0,
        y2 + 31.0,
        8.5,
        false,
        PDF_DARK,
        &format!(
            "{}: {} ({} transfers)",
            t(loc, "report.handover_audit_total"),
            format_rwf(snap.metrics.handover_audit_total),
            snap.metrics.handover_count
        ),
    );

    y2 += 62.0;
    pdf.text(
        36.0,
        y2,
        10.5,
        true,
        PDF_DARK,
        &t(loc, "report.true_net_worth_title"),
    );
    y2 += 8.0;
    pdf.fill_rect(36.0, y2, 523.0, 34.0, PDF_SURFACE);
    pdf.stroke_rect(36.0, y2, 523.0, 34.0, 0.75, PDF_BORDER);
    pdf.text(
        46.0,
        y2 + 14.0,
        8.0,
        false,
        PDF_MUTED,
        &truncate_chars(&t(loc, "report.net_worth_formula"), 74),
    );
    pdf.text_right(
        550.0,
        y2 + 22.0,
        10.5,
        true,
        PDF_TEAL,
        &format_rwf(snap.all.true_net_worth),
    );

    y2 += 52.0;
    pdf.text(
        36.0,
        y2,
        10.5,
        true,
        PDF_DARK,
        &t(loc, "report.loans_debts_title"),
    );
    y2 += 10.0;
    for l in snap.all.loans.iter().take(6) {
        pdf.stroke_rect(36.0, y2, 523.0, 18.0, 0.5, PDF_BORDER);
        let dir = match l.direction {
            LoanDirection::Lent => t(loc, "report.direction_lent"),
            LoanDirection::Borrowed => t(loc, "report.direction_borrowed"),
        };
        pdf.text(
            44.0,
            y2 + 12.0,
            8.5,
            true,
            PDF_DARK,
            &truncate_chars(&l.counterparty, 26),
        );
        pdf.text(
            230.0,
            y2 + 12.0,
            8.0,
            false,
            PDF_MUTED,
            &truncate_chars(&dir, 22),
        );
        pdf.text_right(
            550.0,
            y2 + 12.0,
            8.5,
            false,
            PDF_DARK,
            &format_rwf(l.remaining),
        );
        y2 += 18.0;
    }

    y2 += 18.0;
    pdf.text(
        36.0,
        y2,
        10.5,
        true,
        PDF_DARK,
        &t(loc, "report.completed_active_projects"),
    );
    y2 += 10.0;
    for p in snap.all.projects.iter().take(6) {
        pdf.stroke_rect(36.0, y2, 523.0, 18.0, 0.5, PDF_BORDER);
        pdf.text(
            44.0,
            y2 + 12.0,
            8.5,
            false,
            PDF_DARK,
            &truncate_chars(&p.name, 34),
        );
        pdf.text_right(
            460.0,
            y2 + 12.0,
            8.5,
            false,
            PDF_TEAL,
            &format_rwf(p.allocated_amount),
        );
        pdf.text_right(
            550.0,
            y2 + 12.0,
            8.5,
            true,
            PDF_DARK,
            &format!("{}%", p.pct),
        );
        y2 += 18.0;
    }

    draw_pdf_footer(&mut pdf, snap, 2, total_pages_est);

    // === PAGES 3+: Full Line-by-Line Transaction Appendix ===
    if include_appendix {
        let rows = &snap.period_transactions;
        let per_page = 36usize;
        let chunks: Vec<_> = if rows.is_empty() {
            vec![&rows[..]]
        } else {
            rows.chunks(per_page).collect()
        };
        for (page_idx, chunk) in chunks.iter().enumerate() {
            pdf.next_page();
            draw_pdf_header(&mut pdf, snap, true);
            let mut ay = 104.0;
            pdf.text(
                36.0,
                ay,
                10.0,
                true,
                PDF_DARK,
                &t(loc, "report.ledger_appendix_title"),
            );
            ay += 10.0;
            pdf.fill_rect(36.0, ay, 523.0, 18.0, PDF_DARK);
            pdf.text(
                42.0,
                ay + 12.0,
                7.5,
                true,
                PDF_WHITE,
                &t(loc, "report.col_date"),
            );
            pdf.text(
                98.0,
                ay + 12.0,
                7.5,
                true,
                PDF_WHITE,
                &t(loc, "report.col_category"),
            );
            pdf.text(
                196.0,
                ay + 12.0,
                7.5,
                true,
                PDF_WHITE,
                &t(loc, "report.col_description"),
            );
            pdf.text(
                366.0,
                ay + 12.0,
                7.5,
                true,
                PDF_WHITE,
                &t(loc, "report.col_wallet"),
            );
            pdf.text_right(
                552.0,
                ay + 12.0,
                7.5,
                true,
                PDF_WHITE,
                &t(loc, "report.col_amount"),
            );
            ay += 18.0;

            if chunk.is_empty() {
                pdf.text(
                    42.0,
                    ay + 14.0,
                    8.5,
                    false,
                    PDF_MUTED,
                    &t(loc, "report.no_data_in_period"),
                );
            } else {
                for row in *chunk {
                    pdf.stroke_rect(36.0, ay, 523.0, 17.0, 0.4, PDF_BORDER);
                    pdf.text(
                        42.0,
                        ay + 12.0,
                        7.5,
                        false,
                        PDF_MUTED,
                        &row.tx_date.format("%Y-%m-%d").to_string(),
                    );
                    pdf.text(
                        98.0,
                        ay + 12.0,
                        7.5,
                        false,
                        PDF_DARK,
                        &truncate_chars(&row.category, 16),
                    );
                    pdf.text(
                        196.0,
                        ay + 12.0,
                        7.5,
                        false,
                        PDF_DARK,
                        &truncate_chars(&row.description, 28),
                    );
                    pdf.text(
                        366.0,
                        ay + 12.0,
                        7.5,
                        false,
                        PDF_MUTED,
                        &truncate_chars(&row.wallet_name, 16),
                    );
                    let amt_col = match row.tx_type {
                        TransactionType::Income => PDF_TEAL,
                        TransactionType::Expense => PDF_RED,
                        TransactionType::Handover => PDF_AMBER_LINE,
                    };
                    pdf.text_right(
                        552.0,
                        ay + 12.0,
                        7.5,
                        true,
                        amt_col,
                        &format_signed_rwf(row.tx_type, row.amount),
                    );
                    ay += 17.0;
                }
            }
            draw_pdf_footer(&mut pdf, snap, 3 + page_idx, total_pages_est);
        }
    }

    pdf.finish()
}

fn draw_pdf_header(pdf: &mut PdfBuilder, snap: &ReportSnapshot, is_appendix: bool) {
    let loc = snap.locale;
    pdf.fill_rect(0.0, 0.0, 595.0, 78.0, PDF_DARK);
    pdf.fill_rect(0.0, 74.0, 595.0, 4.0, PDF_RED);
    pdf.text(36.0, 28.0, 16.0, true, PDF_WHITE, "FAMILION");
    let sub = if is_appendix {
        t(loc, "report.pdf_appendix_subtitle")
    } else {
        t(loc, "report.pdf_summary_subtitle")
    };
    pdf.text(
        36.0,
        48.0,
        9.5,
        false,
        PDF_BORDER,
        &format!("{} - {}", snap.scope_title, sub),
    );
    pdf.text_right(559.0, 28.0, 11.0, true, PDF_WHITE, &snap.window.title);
    pdf.text_right(
        559.0,
        48.0,
        8.5,
        false,
        PDF_BORDER,
        &snap.window.range_label,
    );
}

fn draw_pdf_footer(pdf: &mut PdfBuilder, snap: &ReportSnapshot, page: usize, total: usize) {
    let loc = snap.locale;
    pdf.stroke_rect(36.0, 806.0, 523.0, 0.5, 0.5, PDF_BORDER);
    pdf.text(
        36.0,
        822.0,
        8.0,
        false,
        PDF_MUTED,
        &t(loc, "report.footer_tagline"),
    );
    let page_lbl = t_args(
        loc,
        "report.pdf_page_label",
        &[("page", &page.to_string()), ("total", &total.to_string())],
    );
    pdf.text_right(559.0, 822.0, 8.0, false, PDF_MUTED, &page_lbl);
}
