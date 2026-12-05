use actix_web::{HttpResponse, web};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use umuryango_core_domain::models::{RegisterDeviceRequest, UserDeviceView};
use utoipa::IntoParams;
use uuid::Uuid;

use crate::error::{ApiError, LocalizedErrorResponse};
use crate::middleware::AuthenticatedUser;
use crate::state::AppState;

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListDevicesQuery {
    pub current_fingerprint: Option<String>,
}

#[derive(Debug, sqlx::FromRow)]
struct DeviceRow {
    id: Uuid,
    device_fingerprint: String,
    device_name: String,
    platform: String,
    app_version: String,
    last_seen_at: DateTime<Utc>,
    created_at: DateTime<Utc>,
}

impl DeviceRow {
    fn into_view(self, current_fp: Option<&str>) -> UserDeviceView {
        let is_current = current_fp
            .map(|fp| !fp.is_empty() && fp == self.device_fingerprint)
            .unwrap_or(false);
        UserDeviceView {
            id: self.id,
            device_fingerprint: self.device_fingerprint,
            device_name: self.device_name,
            platform: self.platform,
            app_version: self.app_version,
            last_seen_at: self.last_seen_at,
            created_at: self.created_at,
            is_current,
        }
    }
}

/// List active devices registered to the authenticated user
#[utoipa::path(
    get,
    path = "/api/v1/auth/devices",
    tag = "Auth",
    security(("bearer_auth" = [])),
    params(
        ListDevicesQuery,
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Active user devices", body = Vec<UserDeviceView>),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn list_devices(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    query: web::Query<ListDevicesQuery>,
) -> Result<HttpResponse, ApiError> {
    let current_fp = query
        .current_fingerprint
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let rows = sqlx::query_as::<_, DeviceRow>(
        r#"
        SELECT id, device_fingerprint, device_name, platform, app_version, last_seen_at, created_at
        FROM user_devices
        WHERE user_id = $1 AND revoked_at IS NULL
        ORDER BY last_seen_at DESC
        "#,
    )
    .bind(user.user_id)
    .fetch_all(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    let devices: Vec<UserDeviceView> = rows
        .into_iter()
        .map(|row| row.into_view(current_fp))
        .collect();

    Ok(HttpResponse::Ok().json(devices))
}

/// Register or heartbeat the current device for the authenticated user
#[utoipa::path(
    post,
    path = "/api/v1/auth/devices",
    tag = "Auth",
    security(("bearer_auth" = [])),
    request_body = RegisterDeviceRequest,
    params(
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Registered device record", body = UserDeviceView),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 409, description = "Invalid device fingerprint", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn register_device(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    payload: web::Json<RegisterDeviceRequest>,
) -> Result<HttpResponse, ApiError> {
    let fingerprint = payload.device_fingerprint.trim();
    if fingerprint.is_empty() {
        return Err(ApiError::conflict(
            umuryango_i18n::t(user.locale, "settings.devices_error_invalid"),
            user.locale,
        ));
    }

    let device_name = {
        let trimmed = payload.device_name.trim();
        if trimmed.is_empty() {
            "Familion Device"
        } else {
            trimmed
        }
    };
    let platform = {
        let trimmed = payload.platform.trim();
        if trimmed.is_empty() {
            "unknown"
        } else {
            trimmed
        }
    };
    let app_version = {
        let trimmed = payload.app_version.trim();
        if trimmed.is_empty() { "0.1.0" } else { trimmed }
    };

    let row = sqlx::query_as::<_, DeviceRow>(
        r#"
        INSERT INTO user_devices (
            id, user_id, device_fingerprint, device_name, platform, app_version, last_seen_at, created_at, revoked_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, NOW(), NOW(), NULL)
        ON CONFLICT (user_id, device_fingerprint) DO UPDATE SET
            device_name = excluded.device_name,
            platform = excluded.platform,
            app_version = excluded.app_version,
            last_seen_at = NOW(),
            revoked_at = NULL
        RETURNING id, device_fingerprint, device_name, platform, app_version, last_seen_at, created_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(user.user_id)
    .bind(fingerprint)
    .bind(device_name)
    .bind(platform)
    .bind(app_version)
    .fetch_one(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    Ok(HttpResponse::Ok().json(row.into_view(Some(fingerprint))))
}

/// Revoke / sign out a device session belonging to the authenticated user
#[utoipa::path(
    delete,
    path = "/api/v1/auth/devices/{device_id}",
    tag = "Auth",
    security(("bearer_auth" = [])),
    params(
        ("device_id" = Uuid, Path, description = "Device UUID"),
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Device revoked"),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 404, description = "Device not found", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn revoke_device(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    path: web::Path<Uuid>,
) -> Result<HttpResponse, ApiError> {
    let device_id = path.into_inner();
    let res = sqlx::query(
        r#"
        UPDATE user_devices
        SET revoked_at = NOW()
        WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL
        "#,
    )
    .bind(device_id)
    .bind(user.user_id)
    .execute(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    if res.rows_affected() == 0 {
        return Err(ApiError::not_found(user.locale));
    }

    Ok(HttpResponse::Ok().json(serde_json::json!({ "status": "revoked" })))
}
