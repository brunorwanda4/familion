use chrono::Utc;
use umuryango_i18n::{Locale, t};

use super::checker::apply_ota_bundle_in_memory;
use super::{
    OtaBundlePayload, compute_ota_bundle_hash, deep_merge_json, is_newer_release, sha256_hex_bytes,
    verify_sha256_bytes, verify_sha256_file,
};

#[test]
fn test_sha256_verification_succeeds_and_detects_tampering() {
    let payload = b"umuryango-release-binary-bytes";
    let expected = sha256_hex_bytes(payload);
    assert_eq!(expected.len(), 64);
    assert!(verify_sha256_bytes(payload, &expected).is_ok());

    let wrong = "0".repeat(64);
    let err = verify_sha256_bytes(payload, &wrong).expect_err("mismatch must fail");
    assert!(err.contains("SHA-256 mismatch"));

    let dir = tempfile::tempdir().expect("tempdir");
    let file_path = dir.path().join("artifact.bin");
    std::fs::write(&file_path, payload).expect("write artifact");
    assert!(verify_sha256_file(&file_path, &expected).is_ok());
    assert!(verify_sha256_file(&file_path, &wrong).is_err());
}

#[test]
fn test_build_and_semver_version_comparison() {
    assert!(is_newer_release(1, "0.1.0", 2, "0.1.0"));
    assert!(!is_newer_release(5, "0.2.0", 4, "0.2.1"));
    assert!(!is_newer_release(5, "0.1.0", 5, "0.1.0"));
    assert!(is_newer_release(5, "0.1.0", 5, "0.1.1"));
}

#[test]
fn test_ota_json_hot_reload_updates_i18n_and_rules_in_memory() {
    let base_en: serde_json::Value =
        serde_json::from_str(umuryango_i18n::loader::EN_JSON).expect("valid en.json");
    let base_rw: serde_json::Value =
        serde_json::from_str(umuryango_i18n::loader::RW_JSON).expect("valid rw.json");

    let overlay_en = serde_json::json!({
        "updater": {
            "ota_applied": "Hot-reloaded fixes applied cleanly!"
        }
    });
    let overlay_rw = serde_json::json!({
        "updater": {
            "ota_applied": "Amakuru mashya yakoreshejwe ako kanya!"
        }
    });
    let mut merged_en = base_en.clone();
    deep_merge_json(&mut merged_en, &overlay_en);
    let mut merged_rw = base_rw.clone();
    deep_merge_json(&mut merged_rw, &overlay_rw);

    let rules = serde_json::json!({
        "max_transaction_amount_rwf": 500_000_000_i64,
        "min_password_length": 10,
        "require_handover_note": true
    });
    let flags = serde_json::json!({
        "enable_ota_banner": true
    });
    let hash = compute_ota_bundle_hash(&merged_en, &merged_rw, &rules, &flags);

    let ota = OtaBundlePayload {
        bundle_version: 99,
        bundle_hash: hash.clone(),
        en_json: overlay_en,
        rw_json: overlay_rw,
        validation_rules: rules,
        feature_flags: flags,
        updated_at: Utc::now(),
    };

    let (applied_hash, parsed_rules) =
        apply_ota_bundle_in_memory(&ota, Some(&hash)).expect("OTA apply should succeed");
    assert_eq!(applied_hash, hash);
    assert_eq!(parsed_rules.max_transaction_amount_rwf, 500_000_000);
    assert_eq!(parsed_rules.min_password_length, 10);
    assert!(parsed_rules.require_handover_note);
    assert!(parsed_rules.is_flag_enabled("enable_ota_banner"));
    assert_eq!(
        t(Locale::En, "updater.ota_applied"),
        "Hot-reloaded fixes applied cleanly!"
    );

    // Restore original embedded translations so other tests stay untouched
    umuryango_i18n::reload_bundle(Locale::En, umuryango_i18n::loader::EN_JSON).expect("restore EN");
    umuryango_i18n::reload_bundle(Locale::Rw, umuryango_i18n::loader::RW_JSON).expect("restore RW");
}

#[cfg(target_os = "windows")]
#[test]
fn test_windows_cleanup_old_executables_and_staged_swap() {
    let dir = tempfile::tempdir().expect("tempdir");
    let current = dir.path().join("familion.exe");
    let old_leftover = dir.path().join("previous-run.exe.old");
    let unrelated = dir.path().join("notes.txt");

    std::fs::write(&current, b"v1-binary").expect("write v1");
    std::fs::write(&old_leftover, b"v0-binary").expect("write v0 old");
    std::fs::write(&unrelated, b"keep-me").expect("write unrelated");

    let cleaned = super::windows::cleanup_old_executables_in_dir(dir.path());
    assert_eq!(cleaned, 1);
    assert!(!old_leftover.exists());
    assert!(unrelated.exists());

    let (new_exe, old_exe) = super::windows::stage_paths_for_exe(&current);
    std::fs::write(&new_exe, b"v2-binary").expect("write v2");

    super::windows::apply_staged_binary_swap(&current, &new_exe, &old_exe)
        .expect("staged swap should succeed");

    assert_eq!(std::fs::read(&current).unwrap(), b"v2-binary");
    assert_eq!(std::fs::read(&old_exe).unwrap(), b"v1-binary");
    assert!(!new_exe.exists());
}
