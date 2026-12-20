use actix_web::{App, http::StatusCode, test as actix_test, web};
use serial_test::serial;
use sqlx::postgres::PgPoolOptions;
use tempfile::TempDir;

use super::handlers::has_newer_binary_release;
use super::models::{
    LatestReleaseResponse, OtaBundleResponse, PublishReleaseResponse, compute_ota_bundle_hash,
    deep_merge_json, normalize_platform,
};
use super::storage::{artifact_content_type, compute_bytes_sha256, sanitize_artifact_filename};
use crate::{AppState, configure_app, run_migrations};

#[test]
fn test_has_newer_binary_release_ignores_same_or_older_version() {
    assert!(!has_newer_binary_release("0.1.2", 25, Some("0.1.2"), 1));
    assert!(!has_newer_binary_release("v0.1.2", 25, Some("0.1.2"), 1));
    assert!(!has_newer_binary_release("0.1.2", 25, Some("0.1.3"), 1));
    assert!(has_newer_binary_release("0.1.3", 25, Some("0.1.2"), 25));
    assert!(has_newer_binary_release("0.1.2", 25, None, 1));
    assert!(!has_newer_binary_release("0.1.2", 25, None, 25));
}

#[test]
fn test_platform_normalization_and_filename_sanitization() {
    assert_eq!(normalize_platform("ANDROID").as_deref(), Some("android"));
    assert_eq!(normalize_platform("windows").as_deref(), Some("windows"));
    assert_eq!(normalize_platform("ota").as_deref(), Some("ota"));
    assert_eq!(normalize_platform("beos"), None);

    assert_eq!(
        sanitize_artifact_filename("familion-android-b2.apk").as_deref(),
        Some("familion-android-b2.apk")
    );
    assert_eq!(sanitize_artifact_filename("../etc/passwd"), None);
    assert_eq!(sanitize_artifact_filename("..\\evil.exe"), None);
    assert_eq!(sanitize_artifact_filename(".hidden"), None);
    assert_eq!(
        artifact_content_type("app.apk"),
        "application/vnd.android.package-archive"
    );
    assert_eq!(
        artifact_content_type("app.exe"),
        "application/vnd.microsoft.portable-executable"
    );
}

#[test]
fn test_ota_deep_merge_and_deterministic_hash() {
    let mut base = serde_json::json!({
        "common": { "app_name": "Old", "keep": "yes" },
        "updater": { "up_to_date": "Up to date" }
    });
    let overlay = serde_json::json!({
        "common": { "app_name": "New" }
    });
    deep_merge_json(&mut base, &overlay);
    assert_eq!(base["common"]["app_name"], "New");
    assert_eq!(base["common"]["keep"], "yes");
    assert_eq!(base["updater"]["up_to_date"], "Up to date");

    let a = serde_json::json!({ "b": 2, "a": { "y": 1, "x": 0 } });
    let b = serde_json::json!({ "a": { "x": 0, "y": 1 }, "b": 2 });
    let empty = serde_json::json!({});
    assert_eq!(
        compute_ota_bundle_hash(&a, &empty, &empty, &empty),
        compute_ota_bundle_hash(&b, &empty, &empty, &empty)
    );
}

#[tokio::test]
#[serial]
async fn test_releases_publish_multipart_latest_ota_and_artifact_download() {
    let _ = dotenvy::dotenv();
    let Ok(db_url) = std::env::var("DATABASE_URL") else {
        return;
    };
    let Ok(pool) = PgPoolOptions::new()
        .max_connections(3)
        .connect(&db_url)
        .await
    else {
        return;
    };
    run_migrations(&pool)
        .await
        .expect("migrations should succeed");

    let tmp_dir = TempDir::new().expect("tempdir");
    unsafe {
        std::env::set_var("RELEASE_TOKEN", "test_release_token_123");
        std::env::set_var("RELEASES_ARTIFACTS_DIR", tmp_dir.path());
    }

    let state = web::Data::new(AppState::new(
        pool.clone(),
        "test_jwt_secret".to_string(),
        "http://127.0.0.1:4433".to_string(),
    ));
    let app =
        actix_test::init_service(App::new().app_data(state.clone()).configure(configure_app)).await;

    let sample_bytes = b"MZ-mock-windows-binary-payload-v2";
    let sha = compute_bytes_sha256(sample_bytes);
    let boundary = "----FAMILION_BOUNDARY_42";
    let mut body = Vec::new();
    let fields = [
        ("platform", "windows"),
        ("version_name", "0.2.0"),
        ("build_number", "999001"),
        ("sha256", sha.as_str()),
        ("is_mandatory", "false"),
        ("release_notes_en", "Windows build fix"),
        ("release_notes_rw", "Ikosorwa rya Windows"),
    ];
    for (k, v) in fields {
        body.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"familion-win-999001.exe\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(sample_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    // 1. Unauthorized publish is rejected with 401
    let unauth_req = actix_test::TestRequest::post()
        .uri("/api/v1/releases/publish")
        .insert_header((
            "Content-Type",
            format!("multipart/form-data; boundary={boundary}"),
        ))
        .set_payload(body.clone())
        .to_request();
    let unauth_resp = actix_test::call_service(&app, unauth_req).await;
    assert_eq!(unauth_resp.status(), StatusCode::UNAUTHORIZED);

    // 2. Authorized multipart publish succeeds and stores artifact
    let pub_req = actix_test::TestRequest::post()
        .uri("/api/v1/releases/publish")
        .insert_header(("X-Release-Token", "test_release_token_123"))
        .insert_header((
            "Content-Type",
            format!("multipart/form-data; boundary={boundary}"),
        ))
        .set_payload(body)
        .to_request();
    let pub_resp = actix_test::call_service(&app, pub_req).await;
    assert_eq!(pub_resp.status(), StatusCode::CREATED);
    let published: PublishReleaseResponse = actix_test::read_body_json(pub_resp).await;
    assert_eq!(published.platform, "windows");
    assert_eq!(published.build_number, 999001);
    assert_eq!(published.sha256, sha);

    // 3. Download stored artifact
    let dl_req = actix_test::TestRequest::get()
        .uri("/releases/artifacts/familion-win-999001.exe")
        .to_request();
    let dl_resp = actix_test::call_service(&app, dl_req).await;
    assert_eq!(dl_resp.status(), StatusCode::OK);
    let dl_bytes = actix_test::read_body(dl_resp).await;
    assert_eq!(dl_bytes.as_ref(), sample_bytes);

    // 4. Check latest release and OTA bundle hash consistency
    let latest_req = actix_test::TestRequest::get()
        .uri("/api/v1/releases/latest?platform=windows&current_build=1")
        .to_request();
    let latest_resp = actix_test::call_service(&app, latest_req).await;
    assert_eq!(latest_resp.status(), StatusCode::OK);
    let latest: LatestReleaseResponse = actix_test::read_body_json(latest_resp).await;
    assert!(latest.has_binary_update);

    let same_ver_req = actix_test::TestRequest::get()
        .uri("/api/v1/releases/latest?platform=windows&current_build=1&current_version=0.2.0")
        .to_request();
    let same_ver_resp = actix_test::call_service(&app, same_ver_req).await;
    assert_eq!(same_ver_resp.status(), StatusCode::OK);
    let same_ver: LatestReleaseResponse = actix_test::read_body_json(same_ver_resp).await;
    assert!(!same_ver.has_binary_update);
    assert!(latest.has_ota_update);
    assert_eq!(
        latest.latest_release.as_ref().map(|r| r.build_number),
        Some(999001)
    );

    let ota_req = actix_test::TestRequest::get()
        .uri("/api/v1/releases/ota-bundle")
        .to_request();
    let ota_resp = actix_test::call_service(&app, ota_req).await;
    assert_eq!(ota_resp.status(), StatusCode::OK);
    let ota: OtaBundleResponse = actix_test::read_body_json(ota_resp).await;
    assert_eq!(ota.bundle_hash, latest.ota_bundle_hash);

    // Clean up test release row so dev DB stays pristine
    let _ = sqlx::query("DELETE FROM app_releases WHERE id = $1")
        .bind(published.id)
        .execute(&pool)
        .await;
}
