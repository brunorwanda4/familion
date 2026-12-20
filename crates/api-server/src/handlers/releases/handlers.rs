use actix_multipart::Multipart;
use actix_web::{HttpRequest, HttpResponse, web};
use chrono::{DateTime, Utc};
use futures_util::{StreamExt, TryStreamExt};
use semver::Version;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use umuryango_core_domain::{DomainError, RealtimeEvent};
use umuryango_i18n::{Locale, loader::EN_JSON, loader::RW_JSON, t};
use uuid::Uuid;

use crate::error::{ApiError, LocalizedErrorResponse};
use crate::middleware::RequestLocale;
use crate::state::AppState;

use super::models::{
    CheckReleaseQuery, CheckReleaseResponse, LatestReleaseQuery, LatestReleaseResponse,
    OtaBundleResponse, PublishOtaPayload, PublishOtaResponse, PublishReleasePayload,
    PublishReleaseResponse, ReleaseMetadata, compute_ota_bundle_hash, deep_merge_json,
    default_validation_rules, merge_embedded_locale_bundle, normalize_platform,
};
use super::storage::{
    artifacts_dir, default_artifact_filename, resolve_public_artifact_url,
    sanitize_artifact_filename, stream_artifact_response, verify_release_token,
};

#[derive(sqlx::FromRow)]
struct LatestReleaseRow {
    id: Uuid,
    platform: String,
    version_name: String,
    build_number: i32,
    sha256: String,
    download_url: String,
    is_mandatory: bool,
    release_notes_en: String,
    release_notes_rw: String,
    created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct LegacyReleaseRow {
    version: String,
    download_url: String,
    sha256_checksum: String,
    release_notes_en: Option<String>,
    release_notes_rw: Option<String>,
    is_mandatory: bool,
}

#[derive(sqlx::FromRow)]
struct OtaRow {
    bundle_version: i32,
    translations_en_json: serde_json::Value,
    translations_rw_json: serde_json::Value,
    validation_rules_json: serde_json::Value,
    feature_flags_json: serde_json::Value,
    updated_at: DateTime<Utc>,
}

impl From<LatestReleaseRow> for ReleaseMetadata {
    fn from(row: LatestReleaseRow) -> Self {
        Self {
            id: row.id,
            platform: row.platform.trim().to_ascii_lowercase(),
            version_name: row.version_name.trim().to_string(),
            build_number: row.build_number.max(0) as u32,
            sha256: row.sha256.trim().to_string(),
            download_url: row.download_url,
            is_mandatory: row.is_mandatory,
            release_notes_en: row.release_notes_en,
            release_notes_rw: row.release_notes_rw,
            created_at: row.created_at,
        }
    }
}

pub(crate) async fn load_effective_ota_bundle(
    db: &sqlx::PgPool,
    loc: Locale,
) -> Result<OtaBundleResponse, ApiError> {
    let ota_opt = sqlx::query_as::<_, OtaRow>(
        r#"
        SELECT bundle_version, translations_en_json, translations_rw_json,
               validation_rules_json, feature_flags_json, updated_at
        FROM ota_bundles
        ORDER BY bundle_version DESC
        LIMIT 1
        "#,
    )
    .fetch_optional(db)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    let (bundle_version, en_override, rw_override, rules_override, feature_flags, updated_at) =
        match ota_opt {
            Some(row) => (
                row.bundle_version,
                row.translations_en_json,
                row.translations_rw_json,
                row.validation_rules_json,
                row.feature_flags_json,
                row.updated_at,
            ),
            None => (
                1,
                serde_json::json!({}),
                serde_json::json!({}),
                serde_json::json!({}),
                serde_json::json!({}),
                Utc::now(),
            ),
        };

    let en_json = merge_embedded_locale_bundle(EN_JSON, &en_override);
    let rw_json = merge_embedded_locale_bundle(RW_JSON, &rw_override);
    let mut validation_rules = default_validation_rules();
    deep_merge_json(&mut validation_rules, &rules_override);
    let bundle_hash =
        compute_ota_bundle_hash(&en_json, &rw_json, &validation_rules, &feature_flags);

    Ok(OtaBundleResponse {
        bundle_version,
        bundle_hash,
        en_json,
        rw_json,
        validation_rules,
        feature_flags,
        updated_at,
    })
}

pub(crate) fn has_newer_binary_release(
    latest_version: &str,
    latest_build: u32,
    current_version: Option<&str>,
    current_build: u32,
) -> bool {
    let clean_curr = current_version
        .map(str::trim)
        .map(|v| v.trim_start_matches(['v', 'V']))
        .filter(|v| !v.is_empty());
    if let Some(curr_str) = clean_curr
        && let (Ok(curr_ver), Ok(latest_ver)) = (
            Version::parse(curr_str),
            Version::parse(latest_version.trim().trim_start_matches(['v', 'V'])),
        )
    {
        return latest_ver > curr_ver;
    }
    latest_build > current_build
}

/// Check latest binary release & live OTA bundle status by build number
#[utoipa::path(
    get,
    path = "/api/v1/releases/latest",
    tag = "Releases",
    security(),
    params(
        LatestReleaseQuery,
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Latest binary release and OTA hash status", body = LatestReleaseResponse),
        (status = 422, description = "Invalid platform requested", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn get_latest_release(
    data: web::Data<AppState>,
    locale: RequestLocale,
    query: web::Query<LatestReleaseQuery>,
) -> Result<HttpResponse, ApiError> {
    let loc = locale.0;
    let platform = normalize_platform(&query.platform).ok_or_else(|| {
        ApiError::domain(
            DomainError::ValidationError(t(loc, "errors.release_invalid_platform")),
            loc,
        )
    })?;
    let current_build = query.current_build.unwrap_or(0);

    let row_opt = sqlx::query_as::<_, LatestReleaseRow>(
        r#"
        SELECT id, platform,
               COALESCE(NULLIF(TRIM(version_name), ''), version, '0.1.0') AS version_name,
               build_number,
               TRIM(COALESCE(NULLIF(TRIM(sha256), ''), sha256_checksum, '')) AS sha256,
               download_url, is_mandatory,
               COALESCE(release_notes_en, '') AS release_notes_en,
               COALESCE(release_notes_rw, '') AS release_notes_rw,
               COALESCE(created_at, published_at, NOW()) AS created_at
        FROM app_releases
        WHERE LOWER(platform) = $1
        ORDER BY build_number DESC, created_at DESC
        LIMIT 1
        "#,
    )
    .bind(&platform)
    .fetch_optional(&data.db)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    let latest_release = row_opt.map(ReleaseMetadata::from);
    let has_binary_update = latest_release.as_ref().is_some_and(|rel| {
        has_newer_binary_release(
            &rel.version_name,
            rel.build_number,
            query.current_version.as_deref(),
            current_build,
        )
    });

    let ota = load_effective_ota_bundle(&data.db, loc).await?;
    let has_ota_update = !ota.bundle_hash.is_empty()
        && query
            .current_ota_hash
            .as_deref()
            .map(str::trim)
            .filter(|h| !h.is_empty())
            != Some(ota.bundle_hash.as_str());

    Ok(HttpResponse::Ok().json(LatestReleaseResponse {
        has_binary_update,
        latest_release,
        has_ota_update,
        ota_bundle_hash: ota.bundle_hash,
    }))
}

/// Legacy release check endpoint (kept for backward compatibility)
#[utoipa::path(
    get,
    path = "/api/v1/releases/check",
    tag = "Releases",
    security(),
    params(
        CheckReleaseQuery,
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Release check result", body = CheckReleaseResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn check_release(
    data: web::Data<AppState>,
    locale: RequestLocale,
    query: web::Query<CheckReleaseQuery>,
) -> Result<HttpResponse, ApiError> {
    let loc = locale.0;
    let platform_norm = query.platform.trim().to_ascii_lowercase();

    let release_opt = sqlx::query_as::<_, LegacyReleaseRow>(
        r#"
        SELECT COALESCE(NULLIF(TRIM(version_name), ''), version, '0.1.0') AS version,
               download_url,
               TRIM(COALESCE(NULLIF(TRIM(sha256), ''), sha256_checksum, '')) AS sha256_checksum,
               release_notes_en, release_notes_rw, is_mandatory
        FROM app_releases
        WHERE LOWER(platform) = $1
        ORDER BY build_number DESC, created_at DESC
        LIMIT 1
        "#,
    )
    .bind(&platform_norm)
    .fetch_optional(&data.db)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    let ota_bundle_version = sqlx::query_scalar::<_, i32>(
        "SELECT bundle_version FROM ota_bundles ORDER BY bundle_version DESC LIMIT 1",
    )
    .fetch_optional(&data.db)
    .await
    .unwrap_or(None)
    .unwrap_or(1);

    let clean_curr = query.current_version.trim().trim_start_matches('v');
    let curr_semver = Version::parse(clean_curr).unwrap_or_else(|_| Version::new(0, 0, 0));

    match release_opt {
        Some(rel) => {
            let clean_latest = rel.version.trim().trim_start_matches('v');
            let latest_semver =
                Version::parse(clean_latest).unwrap_or_else(|_| Version::new(0, 0, 0));
            let update_available = latest_semver > curr_semver;
            let release_notes = if loc == Locale::Rw {
                rel.release_notes_rw.or(rel.release_notes_en)
            } else {
                rel.release_notes_en.or(rel.release_notes_rw)
            };

            Ok(HttpResponse::Ok().json(CheckReleaseResponse {
                update_available,
                current_version: query.current_version.clone(),
                latest_version: rel.version,
                is_mandatory: rel.is_mandatory && update_available,
                download_url: update_available.then_some(rel.download_url),
                sha256_checksum: update_available.then_some(rel.sha256_checksum),
                release_notes,
                ota_bundle_version,
            }))
        }
        None => Ok(HttpResponse::Ok().json(CheckReleaseResponse {
            update_available: false,
            current_version: query.current_version.clone(),
            latest_version: query.current_version.clone(),
            is_mandatory: false,
            download_url: None,
            sha256_checksum: None,
            release_notes: None,
            ota_bundle_version,
        })),
    }
}

/// Fetch latest hot-reloadable OTA JSON bundle (translations, rules, feature flags)
#[utoipa::path(
    get,
    path = "/api/v1/releases/ota-bundle",
    tag = "Releases",
    security(),
    params(
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Latest OTA bundle retrieved", body = OtaBundleResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn get_ota_bundle(
    data: web::Data<AppState>,
    locale: RequestLocale,
) -> Result<HttpResponse, ApiError> {
    let ota = load_effective_ota_bundle(&data.db, locale.0).await?;
    Ok(HttpResponse::Ok().json(ota))
}

#[derive(Default)]
struct ParsedPublishInput {
    platform: Option<String>,
    version_name: Option<String>,
    build_number: Option<u32>,
    sha256: Option<String>,
    download_url: Option<String>,
    is_mandatory: Option<bool>,
    release_notes_en: Option<String>,
    release_notes_rw: Option<String>,
    en_json: Option<serde_json::Value>,
    rw_json: Option<serde_json::Value>,
    validation_rules: Option<serde_json::Value>,
    feature_flags: Option<serde_json::Value>,
    uploaded_temp_path: Option<std::path::PathBuf>,
    uploaded_filename: Option<String>,
    uploaded_sha256: Option<String>,
    uploaded_json_bytes: Option<Vec<u8>>,
}

async fn read_field_text(
    mut field: actix_multipart::Field,
    limit: usize,
) -> Result<String, ApiError> {
    let mut buf = Vec::new();
    while let Some(chunk) = field.next().await {
        let bytes = chunk.map_err(|e| ApiError::internal(e.to_string(), Locale::En))?;
        if buf.len() + bytes.len() > limit {
            return Err(ApiError::domain(
                DomainError::ValidationError("Field payload too large".to_string()),
                Locale::En,
            ));
        }
        buf.extend_from_slice(&bytes);
    }
    Ok(String::from_utf8_lossy(&buf).trim().to_string())
}

async fn parse_multipart_publish(
    req: &HttpRequest,
    payload: web::Payload,
    loc: Locale,
) -> Result<ParsedPublishInput, ApiError> {
    let mut multipart = Multipart::new(req.headers(), payload);
    let mut out = ParsedPublishInput::default();
    let dir = artifacts_dir();

    while let Some(mut field) = multipart.try_next().await.map_err(|_| {
        ApiError::domain(
            DomainError::ValidationError(t(loc, "errors.release_invalid_payload")),
            loc,
        )
    })? {
        let name = field.name().unwrap_or_default().to_ascii_lowercase();
        if matches!(name.as_str(), "file" | "artifact" | "binary" | "ota_bundle") {
            tokio::fs::create_dir_all(&dir)
                .await
                .map_err(|e| ApiError::internal(e.to_string(), loc))?;
            let orig_name = field
                .content_disposition()
                .and_then(|cd| cd.get_filename())
                .and_then(sanitize_artifact_filename);
            out.uploaded_filename = orig_name;

            let tmp_path = dir.join(format!(".tmp-{}", Uuid::new_v4()));
            let mut file = tokio::fs::File::create(&tmp_path)
                .await
                .map_err(|e| ApiError::internal(e.to_string(), loc))?;
            let mut hasher = Sha256::new();
            let mut ota_buf = Vec::new();
            let maybe_json = name == "ota_bundle"
                || out
                    .uploaded_filename
                    .as_deref()
                    .is_some_and(|n| n.ends_with(".json"));

            while let Some(chunk) = field.next().await {
                let bytes = chunk.map_err(|e| ApiError::internal(e.to_string(), loc))?;
                hasher.update(&bytes);
                if maybe_json && ota_buf.len() + bytes.len() <= 8 * 1024 * 1024 {
                    ota_buf.extend_from_slice(&bytes);
                }
                file.write_all(&bytes)
                    .await
                    .map_err(|e| ApiError::internal(e.to_string(), loc))?;
            }
            file.flush()
                .await
                .map_err(|e| ApiError::internal(e.to_string(), loc))?;
            out.uploaded_temp_path = Some(tmp_path);
            out.uploaded_sha256 = Some(format!("{:x}", hasher.finalize()));
            if !ota_buf.is_empty() {
                out.uploaded_json_bytes = Some(ota_buf);
            }
            continue;
        }

        let text = read_field_text(field, 4 * 1024 * 1024).await?;
        match name.as_str() {
            "platform" => out.platform = Some(text),
            "version_name" | "version" => out.version_name = Some(text),
            "build_number" => {
                out.build_number = text.parse::<u32>().ok();
            }
            "sha256" | "sha256_checksum" => {
                if !text.is_empty() {
                    out.sha256 = Some(text.to_ascii_lowercase());
                }
            }
            "download_url" => {
                if !text.is_empty() {
                    out.download_url = Some(text);
                }
            }
            "is_mandatory" => {
                out.is_mandatory = Some(matches!(
                    text.to_ascii_lowercase().as_str(),
                    "true" | "1" | "yes"
                ));
            }
            "release_notes_en" => out.release_notes_en = Some(text),
            "release_notes_rw" => out.release_notes_rw = Some(text),
            "en_json" => out.en_json = serde_json::from_str(&text).ok(),
            "rw_json" => out.rw_json = serde_json::from_str(&text).ok(),
            "validation_rules" => out.validation_rules = serde_json::from_str(&text).ok(),
            "feature_flags" => out.feature_flags = serde_json::from_str(&text).ok(),
            _ => {}
        }
    }

    Ok(out)
}

async fn parse_json_publish(
    mut payload: web::Payload,
    loc: Locale,
) -> Result<ParsedPublishInput, ApiError> {
    let mut body = Vec::new();
    while let Some(chunk) = payload.next().await {
        let bytes = chunk.map_err(|_| {
            ApiError::domain(
                DomainError::ValidationError(t(loc, "errors.release_invalid_payload")),
                loc,
            )
        })?;
        if body.len() + bytes.len() > 16 * 1024 * 1024 {
            return Err(ApiError::domain(
                DomainError::ValidationError(t(loc, "errors.release_invalid_payload")),
                loc,
            ));
        }
        body.extend_from_slice(&bytes);
    }
    let json: PublishReleasePayload = serde_json::from_slice(&body).map_err(|_| {
        ApiError::domain(
            DomainError::ValidationError(t(loc, "errors.release_invalid_payload")),
            loc,
        )
    })?;

    Ok(ParsedPublishInput {
        platform: Some(json.platform),
        version_name: Some(json.version_name),
        build_number: json.build_number,
        sha256: json.sha256.map(|s| s.trim().to_ascii_lowercase()),
        download_url: json.download_url,
        is_mandatory: json.is_mandatory,
        release_notes_en: json.release_notes_en,
        release_notes_rw: json.release_notes_rw,
        en_json: json.en_json,
        rw_json: json.rw_json,
        validation_rules: json.validation_rules,
        feature_flags: json.feature_flags,
        ..Default::default()
    })
}

async fn persist_ota_if_present(
    data: &web::Data<AppState>,
    parsed: &ParsedPublishInput,
    build_number: u32,
    loc: Locale,
) -> Result<Option<String>, ApiError> {
    let mut en_override = parsed.en_json.clone();
    let mut rw_override = parsed.rw_json.clone();
    let mut rules_override = parsed.validation_rules.clone();
    let mut feature_flags = parsed.feature_flags.clone();

    if let Some(ref bytes) = parsed.uploaded_json_bytes
        && let Ok(val) = serde_json::from_slice::<serde_json::Value>(bytes)
    {
        if en_override.is_none() {
            en_override = val
                .get("en_json")
                .or_else(|| val.get("translations_en"))
                .cloned();
        }
        if rw_override.is_none() {
            rw_override = val
                .get("rw_json")
                .or_else(|| val.get("translations_rw"))
                .cloned();
        }
        if rules_override.is_none() {
            rules_override = val.get("validation_rules").cloned();
        }
        if feature_flags.is_none() {
            feature_flags = val.get("feature_flags").cloned();
        }
    }

    if en_override.is_none()
        && rw_override.is_none()
        && rules_override.is_none()
        && feature_flags.is_none()
    {
        return Ok(None);
    }

    let en_val = en_override.unwrap_or_else(|| serde_json::json!({}));
    let rw_val = rw_override.unwrap_or_else(|| serde_json::json!({}));
    let rules_val = rules_override.unwrap_or_else(|| serde_json::json!({}));
    let flags_val = feature_flags.unwrap_or_else(|| serde_json::json!({}));

    let merged_en = merge_embedded_locale_bundle(EN_JSON, &en_val);
    let merged_rw = merge_embedded_locale_bundle(RW_JSON, &rw_val);
    let mut merged_rules = default_validation_rules();
    deep_merge_json(&mut merged_rules, &rules_val);
    let bundle_hash = compute_ota_bundle_hash(&merged_en, &merged_rw, &merged_rules, &flags_val);

    let next_ver = if build_number > 0 {
        build_number as i32
    } else {
        sqlx::query_scalar::<_, i32>("SELECT COALESCE(MAX(bundle_version), 0) + 1 FROM ota_bundles")
            .fetch_one(&data.db)
            .await
            .unwrap_or(1)
    };

    sqlx::query(
        r#"
        INSERT INTO ota_bundles (
            id, bundle_version, bundle_hash, translations_en_json,
            translations_rw_json, validation_rules_json, feature_flags_json, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
        ON CONFLICT (bundle_version) DO UPDATE SET
            bundle_hash = EXCLUDED.bundle_hash,
            translations_en_json = EXCLUDED.translations_en_json,
            translations_rw_json = EXCLUDED.translations_rw_json,
            validation_rules_json = EXCLUDED.validation_rules_json,
            feature_flags_json = EXCLUDED.feature_flags_json,
            updated_at = NOW()
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(next_ver)
    .bind(&bundle_hash)
    .bind(&en_val)
    .bind(&rw_val)
    .bind(&rules_val)
    .bind(&flags_val)
    .execute(&data.db)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    Ok(Some(bundle_hash))
}

/// Publish a new Android APK, Windows binary, or OTA bundle (protected by X-Release-Token)
#[utoipa::path(
    post,
    path = "/api/v1/releases/publish",
    tag = "Releases",
    security(
        ("release_token" = []),
        ("admin_key" = []),
        ("bearer_auth" = [])
    ),
    params(
        ("X-Release-Token" = Option<String>, Header, description = "CI/Admin Release Token"),
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    request_body = PublishReleasePayload,
    responses(
        (status = 201, description = "Release published successfully", body = PublishReleaseResponse),
        (status = 401, description = "Unauthorized release publisher", body = LocalizedErrorResponse),
        (status = 422, description = "Validation or checksum error", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn publish_release(
    req: HttpRequest,
    data: web::Data<AppState>,
    locale: RequestLocale,
    payload: web::Payload,
) -> Result<HttpResponse, ApiError> {
    let loc = locale.0;
    if !verify_release_token(&req) {
        return Err(ApiError::unauthorized(
            t(loc, "errors.release_unauthorized"),
            loc,
        ));
    }

    let is_multipart = req
        .headers()
        .get(actix_web::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|ct| ct.to_ascii_lowercase().starts_with("multipart/form-data"));

    let parsed = if is_multipart {
        parse_multipart_publish(&req, payload, loc).await?
    } else {
        parse_json_publish(payload, loc).await?
    };

    let cleanup_tmp = |path: &Option<std::path::PathBuf>| {
        if let Some(p) = path {
            let _ = std::fs::remove_file(p);
        }
    };

    let platform = match parsed.platform.as_deref().and_then(normalize_platform) {
        Some(p) => p,
        None => {
            cleanup_tmp(&parsed.uploaded_temp_path);
            return Err(ApiError::domain(
                DomainError::ValidationError(t(loc, "errors.release_invalid_platform")),
                loc,
            ));
        }
    };

    let version_name = parsed
        .version_name
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or("0.1.0")
        .to_string();
    let build_number = parsed.build_number.unwrap_or(1);

    let ota_hash = persist_ota_if_present(&data, &parsed, build_number, loc).await?;

    let final_sha256 = match (&parsed.uploaded_sha256, &parsed.sha256) {
        (Some(computed), Some(provided)) if computed != provided => {
            cleanup_tmp(&parsed.uploaded_temp_path);
            return Err(ApiError::domain(
                DomainError::ValidationError(t(loc, "errors.release_checksum_mismatch")),
                loc,
            ));
        }
        (Some(computed), _) => computed.clone(),
        (None, Some(provided)) if !provided.is_empty() => provided.clone(),
        (None, _) if platform == "ota" => ota_hash.clone().unwrap_or_default(),
        (None, _) => {
            cleanup_tmp(&parsed.uploaded_temp_path);
            return Err(ApiError::domain(
                DomainError::ValidationError(t(loc, "errors.release_missing_artifact")),
                loc,
            ));
        }
    };

    let mut download_url = parsed
        .download_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    if let Some(ref tmp_path) = parsed.uploaded_temp_path {
        let filename = parsed
            .uploaded_filename
            .clone()
            .unwrap_or_else(|| default_artifact_filename(&platform, build_number));
        let dest_path = artifacts_dir().join(&filename);
        tokio::fs::rename(tmp_path, &dest_path)
            .await
            .map_err(|e| ApiError::internal(e.to_string(), loc))?;
        if download_url.is_none() {
            download_url = Some(resolve_public_artifact_url(&req, &filename));
        }
    }

    let resolved_url = match download_url {
        Some(url) => url,
        None if platform == "ota" => "/api/v1/releases/ota-bundle".to_string(),
        None => {
            return Err(ApiError::domain(
                DomainError::ValidationError(t(loc, "errors.release_missing_artifact")),
                loc,
            ));
        }
    };

    let is_mandatory = parsed.is_mandatory.unwrap_or(false);
    let notes_en = parsed.release_notes_en.unwrap_or_default();
    let notes_rw = parsed.release_notes_rw.unwrap_or_default();
    let release_id = Uuid::new_v4();

    sqlx::query(
        r#"
        INSERT INTO app_releases (
            id, platform, version_name, build_number, sha256, download_url,
            is_mandatory, release_notes_en, release_notes_rw, created_at,
            version, sha256_checksum, published_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW(), $3, $5, NOW())
        "#,
    )
    .bind(release_id)
    .bind(&platform)
    .bind(&version_name)
    .bind(build_number as i32)
    .bind(&final_sha256)
    .bind(&resolved_url)
    .bind(is_mandatory)
    .bind(&notes_en)
    .bind(&notes_rw)
    .execute(&data.db)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    data.family_hub
        .broadcast_all(RealtimeEvent::AppUpdateAvailable {
            version: version_name.clone(),
            platform: platform.to_ascii_uppercase(),
            is_mandatory,
        });

    Ok(HttpResponse::Created().json(PublishReleaseResponse {
        status: "published".to_string(),
        id: release_id,
        platform,
        version_name,
        build_number,
        sha256: final_sha256,
        download_url: resolved_url,
        is_mandatory,
    }))
}

/// Serve a stored release artifact binary (.apk, .exe, .json) over HTTP/LAN
#[utoipa::path(
    get,
    path = "/releases/artifacts/{filename}",
    tag = "Releases",
    security(),
    params(
        ("filename" = String, Path, description = "Sanitized release artifact filename")
    ),
    responses(
        (status = 200, description = "Artifact binary stream"),
        (status = 404, description = "Artifact not found", body = LocalizedErrorResponse)
    )
)]
pub async fn download_artifact(
    locale: RequestLocale,
    path: web::Path<String>,
) -> Result<HttpResponse, ApiError> {
    let loc = locale.0;
    let filename =
        sanitize_artifact_filename(&path.into_inner()).ok_or_else(|| ApiError::not_found(loc))?;
    let full_path = artifacts_dir().join(&filename);
    stream_artifact_response(&full_path, &filename, loc).await
}

/// Publish a new over-the-air (OTA) dynamic bundle directly (protected by X-Release-Token)
#[utoipa::path(
    post,
    path = "/api/v1/ota/publish",
    tag = "Releases",
    security(
        ("release_token" = []),
        ("admin_key" = []),
        ("bearer_auth" = [])
    ),
    params(
        ("X-Release-Token" = Option<String>, Header, description = "CI/Admin Release Token"),
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    request_body = PublishOtaPayload,
    responses(
        (status = 201, description = "OTA bundle published successfully", body = PublishOtaResponse),
        (status = 401, description = "Unauthorized release publisher", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn publish_ota_bundle(
    req: HttpRequest,
    data: web::Data<AppState>,
    locale: RequestLocale,
    payload: web::Json<PublishOtaPayload>,
) -> Result<HttpResponse, ApiError> {
    let loc = locale.0;
    if !verify_release_token(&req) {
        return Err(ApiError::unauthorized(
            t(loc, "errors.release_unauthorized"),
            loc,
        ));
    }

    let rules_val = payload
        .validation_rules_json
        .clone()
        .unwrap_or_else(|| serde_json::json!({}));
    let merged_en = merge_embedded_locale_bundle(EN_JSON, &payload.translations_en_json);
    let merged_rw = merge_embedded_locale_bundle(RW_JSON, &payload.translations_rw_json);
    let mut merged_rules = default_validation_rules();
    deep_merge_json(&mut merged_rules, &rules_val);
    let bundle_hash = compute_ota_bundle_hash(
        &merged_en,
        &merged_rw,
        &merged_rules,
        &payload.feature_flags_json,
    );

    sqlx::query(
        r#"
        INSERT INTO ota_bundles (
            id, bundle_version, bundle_hash, translations_en_json,
            translations_rw_json, validation_rules_json, feature_flags_json, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
        ON CONFLICT (bundle_version) DO UPDATE SET
            bundle_hash = EXCLUDED.bundle_hash,
            translations_en_json = EXCLUDED.translations_en_json,
            translations_rw_json = EXCLUDED.translations_rw_json,
            validation_rules_json = EXCLUDED.validation_rules_json,
            feature_flags_json = EXCLUDED.feature_flags_json,
            updated_at = NOW()
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(payload.bundle_version)
    .bind(&bundle_hash)
    .bind(&payload.translations_en_json)
    .bind(&payload.translations_rw_json)
    .bind(&rules_val)
    .bind(&payload.feature_flags_json)
    .execute(&data.db)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    Ok(HttpResponse::Created().json(PublishOtaResponse {
        status: "ota_bundle_published".to_string(),
        bundle_version: payload.bundle_version,
        bundle_hash,
    }))
}
