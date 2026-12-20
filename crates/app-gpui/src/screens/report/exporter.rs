//! Cross-platform file export handlers (PDF, PNG, CSV) for Windows, macOS/Linux, and Android.

use std::path::PathBuf;

use super::exporter_render::{render_report_csv, render_report_png};
use super::exporter_render_pdf::render_report_pdf;
use super::types::ReportSnapshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Pdf,
    Png,
    Csv,
}

impl ExportFormat {
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Png => "png",
            Self::Csv => "csv",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Png => "PNG",
            Self::Csv => "CSV",
        }
    }
}

pub fn export_filename(snap: &ReportSnapshot, fmt: ExportFormat) -> String {
    let scope_slug = if snap.is_family { "family" } else { "personal" };
    let period_slug = match snap.window.period {
        crate::state::ReportPeriod::Day => "day",
        crate::state::ReportPeriod::Week => "week",
        crate::state::ReportPeriod::Month => "month",
        crate::state::ReportPeriod::Year => "year",
        crate::state::ReportPeriod::All => "all",
    };
    let anchor = snap.window.anchor_date.format("%Y-%m-%d");
    format!(
        "familion-{scope_slug}-{period_slug}-{anchor}.{}",
        fmt.extension()
    )
}

#[cfg(all(not(target_arch = "wasm32"), target_os = "android"))]
pub fn resolve_export_dir() -> Result<PathBuf, String> {
    use jni::JavaVM;
    use jni::objects::{JObject, JString, JValue};

    let ctx = ndk_context::android_context();
    let vm_ptr = ctx.vm();
    let activity_ptr = ctx.context();
    if vm_ptr.is_null() || activity_ptr.is_null() {
        return Err("Android context unavailable".to_string());
    }

    let vm = unsafe { JavaVM::from_raw(vm_ptr.cast()) }
        .map_err(|e| format!("Failed to attach JavaVM: {e}"))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| format!("Failed to attach JNI thread: {e}"))?;
    let activity = unsafe { JObject::from_raw(activity_ptr.cast()) };

    // Prefer app-scoped external Download dir, then files dir, then cache dir.
    if let Ok(dl_arg) = env.new_string("Download")
        && let Ok(val) = env.call_method(
            &activity,
            "getExternalFilesDir",
            "(Ljava/lang/String;)Ljava/io/File;",
            &[JValue::Object(&dl_arg)],
        )
        && let Ok(dir_obj) = val.l()
        && !dir_obj.is_null()
        && let Ok(path_val) =
            env.call_method(&dir_obj, "getAbsolutePath", "()Ljava/lang/String;", &[])
        && let Ok(path_obj) = path_val.l()
        && let Ok(jstr) = env.get_string(&JString::from(path_obj))
    {
        return Ok(PathBuf::from(String::from(jstr)).join("reports"));
    }

    for method in ["getFilesDir", "getCacheDir"] {
        if let Ok(val) = env.call_method(&activity, method, "()Ljava/io/File;", &[])
            && let Ok(dir_obj) = val.l()
            && !dir_obj.is_null()
            && let Ok(path_val) =
                env.call_method(&dir_obj, "getAbsolutePath", "()Ljava/lang/String;", &[])
            && let Ok(path_obj) = path_val.l()
            && let Ok(jstr) = env.get_string(&JString::from(path_obj))
        {
            return Ok(PathBuf::from(String::from(jstr)).join("reports"));
        }
    }

    Err("No writable Android directory resolved".to_string())
}

#[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
pub fn resolve_export_dir() -> Result<PathBuf, String> {
    let base = dirs::download_dir()
        .or_else(dirs::document_dir)
        .unwrap_or_else(std::env::temp_dir);
    Ok(base.join("Familion-Reports"))
}

#[cfg(target_arch = "wasm32")]
pub fn resolve_export_dir() -> Result<PathBuf, String> {
    Err("File export directory unavailable on wasm32".to_string())
}

/// Renders and writes the requested report artifact to disk, returning the saved path.
pub fn write_report_export(
    snap: &ReportSnapshot,
    fmt: ExportFormat,
    include_appendix: bool,
) -> Result<PathBuf, String> {
    if cfg!(target_arch = "wasm32") {
        return Err(umuryango_i18n::t(
            snap.locale,
            "report.export_wasm_unavailable",
        ));
    }

    let bytes = match fmt {
        ExportFormat::Pdf => render_report_pdf(snap, include_appendix),
        ExportFormat::Png => render_report_png(snap)?,
        ExportFormat::Csv => render_report_csv(snap),
    };

    let dir = resolve_export_dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("create dir {}: {e}", dir.display()))?;
    let path = dir.join(export_filename(snap, fmt));
    std::fs::write(&path, bytes).map_err(|e| format!("write {}: {e}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, NaiveDate, TimeZone, Utc};
    use rust_decimal::Decimal;
    use umuryango_core_domain::models::{Transaction, TransactionType, Wallet, WalletChannel};
    use umuryango_core_domain::scope::LedgerScope;
    use uuid::Uuid;

    use crate::state::{AppState, ReportPeriod};

    fn dt(y: i32, m: u32, d: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, 10, 0, 0).unwrap()
    }

    fn sample_snapshot() -> ReportSnapshot {
        let uid = Uuid::new_v4();
        let fam_id = Uuid::new_v4();
        let scope = LedgerScope::Family { family_id: fam_id };
        let w1 = Uuid::new_v4();
        let w2 = Uuid::new_v4();
        let now = dt(2026, 11, 28);

        let mut state = AppState::new(uid, "Mugisha".to_string());
        state.active_scope = scope;
        state.active_family_id = Some(fam_id);
        state.active_family_name = Some("Mugisha Family".to_string());
        state.report_period = ReportPeriod::Month;
        state.report_anchor_date = NaiveDate::from_ymd_opt(2026, 11, 15).unwrap();
        state.wallets = vec![
            Wallet {
                id: w1,
                scope,
                channel: WalletChannel::Bank,
                name: "BK Joint".to_string(),
                account_number: None,
                currency: "RWF".to_string(),
                balance: Decimal::from(900_000),
                custodian_id: Some(uid),
                is_active: true,
                created_at: now,
                updated_at: now,
            },
            Wallet {
                id: w2,
                scope,
                channel: WalletChannel::MobileMoney,
                name: "Mama MoMo".to_string(),
                account_number: None,
                currency: "RWF".to_string(),
                balance: Decimal::from(350_000),
                custodian_id: Some(uid),
                is_active: true,
                created_at: now,
                updated_at: now,
            },
        ];
        state.transactions = vec![
            Transaction {
                id: Uuid::new_v4(),
                scope,
                source_wallet_id: w1,
                destination_wallet_id: None,
                tx_type: TransactionType::Income,
                amount: Decimal::from(750_000),
                currency: "RWF".to_string(),
                category: "Salary".to_string(),
                description: Some("November salary".to_string()),
                authorized_by: uid,
                paid_to: None,
                tx_date: dt(2026, 11, 5),
                created_at: dt(2026, 11, 5),
            },
            Transaction {
                id: Uuid::new_v4(),
                scope,
                source_wallet_id: w1,
                destination_wallet_id: Some(w2),
                tx_type: TransactionType::Handover,
                amount: Decimal::from(200_000),
                currency: "RWF".to_string(),
                category: "Handover".to_string(),
                description: Some("Monthly upkeep".to_string()),
                authorized_by: uid,
                paid_to: None,
                tx_date: dt(2026, 11, 8),
                created_at: dt(2026, 11, 8),
            },
            Transaction {
                id: Uuid::new_v4(),
                scope,
                source_wallet_id: w2,
                destination_wallet_id: None,
                tx_type: TransactionType::Expense,
                amount: Decimal::from(180_000),
                currency: "RWF".to_string(),
                category: "Groceries".to_string(),
                description: Some("Kimironko market".to_string()),
                authorized_by: uid,
                paid_to: Some("Kimironko".to_string()),
                tx_date: dt(2026, 11, 12),
                created_at: dt(2026, 11, 12),
            },
        ];
        ReportSnapshot::compute(&state, now)
    }

    #[test]
    fn pdf_export_is_valid_two_page_and_supports_appendix() {
        let snap = sample_snapshot();
        let summary_pdf = render_report_pdf(&snap, false);
        let appendix_pdf = render_report_pdf(&snap, true);

        assert!(summary_pdf.starts_with(b"%PDF-1.4"));
        assert!(summary_pdf.windows(5).any(|w| w == b"%%EOF"));
        assert!(summary_pdf.windows(8).any(|w| w == b"/Count 2"));
        assert!(appendix_pdf.windows(8).any(|w| w == b"/Count 3"));
        assert!(appendix_pdf.len() > summary_pdf.len());
    }

    #[test]
    fn png_export_decodes_cleanly() {
        let snap = sample_snapshot();
        let bytes = render_report_png(&snap).expect("png render");
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

        let decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
        let reader = decoder.read_info().expect("png decode");
        assert_eq!(reader.info().width, 1200);
        assert_eq!(reader.info().height, 1600);
    }

    #[test]
    fn csv_export_contains_summary_and_audit_handover_separation() {
        let snap = sample_snapshot();
        let csv_bytes = render_report_csv(&snap);
        let text = String::from_utf8(csv_bytes).expect("utf8 csv");
        assert!(text.contains("SUMMARY,ExternalIncome,750000,RWF"));
        assert!(text.contains("SUMMARY,Expenses,180000,RWF"));
        assert!(
            text.contains("SUMMARY,HandoverAuditVolume,200000,Excluded from income and expense")
        );
        assert!(text.contains("HANDOVER_AUDIT"));
        assert!(text.contains("Kimironko market"));
    }
}
