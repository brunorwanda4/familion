use chrono::Utc;
use umuryango_i18n::{Locale, t};

use super::checker::apply_ota_bundle_in_memory;
use super::{
    OtaBundlePayload, compute_ota_bundle_hash, deep_merge_json, is_newer_release, sha256_hex_bytes,
    verify_sha256_bytes, verify_sha256_file,
};

#[test]
fn test_sha256_verification_succeeds_and_detects_tampering() {
    let payload = b"familion-release-binary-bytes";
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
    // Same version must never prompt for update even when CI build numbers differ.
    assert!(!is_newer_release(1, "0.1.2", 25, "0.1.2"));
    assert!(!is_newer_release(1, "v0.1.2", 25, "0.1.2"));
    assert!(!is_newer_release(5, "0.1.0", 5, "0.1.0"));
    // Older/downgrade versions must never trigger an update.
    assert!(!is_newer_release(1, "0.2.0", 99, "0.1.9"));
    // Higher semver versions always trigger an update.
    assert!(is_newer_release(5, "0.2.0", 4, "0.2.1"));
    assert!(is_newer_release(5, "0.1.0", 5, "0.1.1"));
    assert!(is_newer_release(1, "0.1.2", 25, "0.1.3"));
}

#[test]
fn test_realtime_update_ignores_same_or_older_version() {
    use umuryango_core_domain::realtime::RealtimeEvent;

    use super::{AppUpdater, UpdateStatus};

    let mut updater = AppUpdater::new("0.1.2");
    updater.handle_realtime_event(&RealtimeEvent::AppUpdateAvailable {
        version: "0.1.2".to_string(),
        platform: "ALL".to_string(),
        is_mandatory: true,
    });
    assert!(matches!(updater.status, UpdateStatus::Idle));

    updater.handle_realtime_event(&RealtimeEvent::AppUpdateAvailable {
        version: "0.1.1".to_string(),
        platform: "ALL".to_string(),
        is_mandatory: true,
    });
    assert!(matches!(updater.status, UpdateStatus::Idle));

    updater.handle_realtime_event(&RealtimeEvent::AppUpdateAvailable {
        version: "0.1.3".to_string(),
        platform: "ALL".to_string(),
        is_mandatory: false,
    });
    assert!(matches!(updater.status, UpdateStatus::Available { .. }));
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

#[test]
fn test_loopback_url_detection() {
    assert!(crate::api_bridge::is_loopback_url("http://127.0.0.1:4433"));
    assert!(crate::api_bridge::is_loopback_url(
        "https://localhost:8080/api/v1"
    ));
    assert!(crate::api_bridge::is_loopback_url("http://[::1]:4433"));
    assert!(crate::api_bridge::is_loopback_url("http://0.0.0.0:4433"));
    assert!(!crate::api_bridge::is_loopback_url(
        "https://api.familion.rw"
    ));
    assert!(!crate::api_bridge::is_loopback_url(
        "https://github.com/brunorwanda4/familion"
    ));
}

#[cfg(feature = "native")]
#[test]
fn test_static_manifest_to_latest_response_and_outcome_selection() {
    use std::collections::HashMap;

    use super::checker::{
        ManifestPlatformRelease, StaticReleaseManifest, UpdateCheckOutcome,
        pick_preferred_update_outcome,
    };

    let mut platforms = HashMap::new();
    platforms.insert(
        "android".to_string(),
        ManifestPlatformRelease {
            platform: "android".to_string(),
            version_name: "0.2.0".to_string(),
            build_number: 12,
            sha256: "abc123".to_string(),
            download_url: "https://example.com/familion-android-arm64.apk".to_string(),
            is_mandatory: false,
            release_notes_en: "Android improvements".to_string(),
            release_notes_rw: "Ibishya kuri Android".to_string(),
            created_at: Utc::now(),
        },
    );

    let manifest = StaticReleaseManifest {
        version_name: "0.2.0".to_string(),
        build_number: 12,
        is_mandatory: true,
        ota_bundle_url: Some("https://example.com/ota-bundle.json".to_string()),
        ota_bundle_hash: "ota-hash-2".to_string(),
        platforms,
    };

    let resp = manifest.to_latest_response("ANDROID", 10, "0.1.1", Some("ota-hash-1"));
    assert!(resp.has_binary_update);
    assert!(resp.has_ota_update);
    assert_eq!(resp.ota_bundle_hash, "ota-hash-2");
    let rel = resp.latest_release.as_ref().expect("android release");
    assert_eq!(rel.build_number, 12);
    assert!(rel.is_mandatory);

    let up_to_date = manifest.to_latest_response("android", 12, "0.2.0", Some("ota-hash-2"));
    assert!(!up_to_date.has_binary_update);
    assert!(!up_to_date.has_ota_update);

    let api_older = manifest
        .to_latest_response("android", 10, "0.1.1", Some("ota-hash-1"))
        .latest_release
        .map(|mut r| {
            r.build_number = 11;
            r.version_name = "0.1.9".to_string();
            super::LatestReleaseResponse {
                has_binary_update: true,
                latest_release: Some(r),
                has_ota_update: false,
                ota_bundle_hash: String::new(),
            }
        })
        .unwrap();

    let manifest_outcome = UpdateCheckOutcome {
        release: resp,
        ota_bundle_url: manifest.ota_bundle_url.clone(),
    };

    let chosen = pick_preferred_update_outcome(Ok(api_older), Ok(manifest_outcome))
        .expect("should pick newer manifest");
    assert_eq!(chosen.release.latest_release.unwrap().build_number, 12);
    assert!(chosen.ota_bundle_url.is_some());
}

#[test]
fn test_dismiss_optional_update_suppresses_same_version_until_newer() {
    use umuryango_core_domain::realtime::RealtimeEvent;

    use super::{AppUpdater, UpdateStatus};

    let mut updater = AppUpdater::new("0.1.0");
    updater.status = UpdateStatus::Available {
        version: "0.1.2".to_string(),
        build_number: 2,
        download_url: "https://example.com/familion.exe".to_string(),
        sha256_checksum: "abc".to_string(),
        is_mandatory: false,
        release_notes: String::new(),
    };

    updater.dismiss_current_update();
    assert!(matches!(updater.status, UpdateStatus::Idle));
    assert!(updater.is_release_dismissed("0.1.2", 2));
    assert!(!updater.is_release_dismissed("0.1.3", 3));

    updater.handle_realtime_event(&RealtimeEvent::AppUpdateAvailable {
        version: "0.1.2".to_string(),
        platform: "ALL".to_string(),
        is_mandatory: false,
    });
    assert!(matches!(updater.status, UpdateStatus::Idle));

    updater.handle_realtime_event(&RealtimeEvent::AppUpdateAvailable {
        version: "0.1.3".to_string(),
        platform: "ALL".to_string(),
        is_mandatory: false,
    });
    assert!(matches!(updater.status, UpdateStatus::Available { .. }));
}

#[test]
fn test_dismiss_does_not_clear_mandatory_update() {
    use super::{AppUpdater, UpdateStatus};

    let mut updater = AppUpdater::new("0.1.0");
    updater.status = UpdateStatus::Available {
        version: "0.2.0".to_string(),
        build_number: 5,
        download_url: "https://example.com/familion.exe".to_string(),
        sha256_checksum: "abc".to_string(),
        is_mandatory: true,
        release_notes: String::new(),
    };

    updater.dismiss_current_update();
    assert!(matches!(updater.status, UpdateStatus::Available { .. }));
    assert!(updater.dismissed_release.is_none());
}

#[cfg(feature = "native")]
#[test]
fn test_dismissed_release_persists_across_restarts_and_resets_for_newer_version() {
    use crate::db_facade::LocalDatabase;

    use super::checker::{restore_dismissed_release_from_db, save_dismissed_release_to_db};
    use super::{AppUpdater, UpdateStatus};

    let db = LocalDatabase::open_in_memory().expect("in-memory sqlite db");

    let mut updater = AppUpdater::new("0.1.0");
    updater.status = UpdateStatus::Available {
        version: "0.1.2".to_string(),
        build_number: 2,
        download_url: "https://example.com/familion.exe".to_string(),
        sha256_checksum: "abc".to_string(),
        is_mandatory: false,
        release_notes: String::new(),
    };
    updater.dismiss_current_update();
    save_dismissed_release_to_db(&db, updater.dismissed_release.as_ref());

    // Simulate closing and reopening the app with a fresh AppUpdater instance
    let mut reopened = AppUpdater::new("0.1.0");
    reopened.dismissed_release = restore_dismissed_release_from_db(&db);

    assert!(reopened.is_release_dismissed("0.1.2", 2));
    assert!(reopened.is_release_dismissed("v0.1.2", 2));
    assert!(reopened.is_release_dismissed("0.1.2", 0));

    // A newer build or a newer version should show again
    assert!(!reopened.is_release_dismissed("0.1.2", 3));
    assert!(!reopened.is_release_dismissed("0.1.3", 3));

    // Clearing persistence removes the saved dismissal
    save_dismissed_release_to_db(&db, None);
    assert!(restore_dismissed_release_from_db(&db).is_none());
}

#[cfg(target_os = "windows")]
#[test]
fn test_windows_cleanup_and_installer_validation() {
    let dir = tempfile::tempdir().expect("tempdir");
    let old_setup = dir.path().join("familion-0.1.2-windows-setup.exe");
    let unrelated_exe = dir.path().join("other-tool.exe");
    let new_setup = dir.path().join("familion-0.1.3-windows-setup.exe");

    std::fs::write(&old_setup, b"old-setup").expect("write old setup");
    std::fs::write(&unrelated_exe, b"keep-me").expect("write unrelated");

    let cleaned = super::windows::cleanup_old_installers_in_dir(dir.path());
    assert_eq!(cleaned, 1);
    assert!(!old_setup.exists());
    assert!(unrelated_exe.exists());

    std::fs::write(&new_setup, b"new-setup").expect("write new setup");
    assert!(super::windows::validate_installer_path(&new_setup, dir.path()).is_ok());

    let outside = tempfile::tempdir().expect("outside tempdir");
    let outside_exe = outside.path().join("familion-0.1.3-windows-setup.exe");
    std::fs::write(&outside_exe, b"outside").expect("write outside");
    assert!(super::windows::validate_installer_path(&outside_exe, dir.path()).is_err());

    let non_exe = dir.path().join("familion-0.1.3-windows-setup.zip");
    std::fs::write(&non_exe, b"zip").expect("write non-exe");
    assert!(super::windows::validate_installer_path(&non_exe, dir.path()).is_err());

    let install_dir = tempfile::tempdir().expect("install tempdir");
    let installed_exe = install_dir.path().join("familion.exe");
    std::fs::write(&installed_exe, b"exe").expect("write exe");
    assert!(!super::windows::is_installed_mode(&installed_exe));

    std::fs::write(install_dir.path().join("unins000.exe"), b"unins").expect("write unins");
    assert!(super::windows::is_installed_mode(&installed_exe));

    assert_eq!(
        super::windows::installer_filename_from_url(
            "https://familion-app.vercel.app/downloads/familion-0.1.4-windows-setup.exe?dl=1"
        ),
        "familion-0.1.4-windows-setup.exe"
    );
    assert_eq!(
        super::windows::installer_filename_from_url("https://familion-app.vercel.app/download"),
        "familion-windows-setup.exe"
    );
}
