use actix_web::{HttpResponse, web};
use serde::Deserialize;
use umuryango_core_domain::models::{
    DeletePushTokenRequest, PushTokenStatusResponse, RegisterPushTokenRequest,
};
use umuryango_i18n::Locale;
use utoipa::IntoParams;
use uuid::Uuid;

use crate::error::{ApiError, LocalizedErrorResponse};
use crate::middleware::AuthenticatedUser;
use crate::state::AppState;

#[derive(Debug, Deserialize, IntoParams)]
pub struct DeletePushTokenQuery {
    pub token: Option<String>,
}

fn normalize_platform(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "ios" => "ios",
        "web" => "web",
        _ => "android",
    }
}

/// Register or update the authenticated user's FCM push token
#[utoipa::path(
    post,
    path = "/api/v1/devices/push-token",
    tag = "Auth",
    security(("bearer_auth" = [])),
    request_body = RegisterPushTokenRequest,
    params(
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Push token registered", body = PushTokenStatusResponse),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 409, description = "Invalid push token", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn register_push_token(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    payload: web::Json<RegisterPushTokenRequest>,
) -> Result<HttpResponse, ApiError> {
    let token = payload.token.trim();
    if token.is_empty() {
        return Err(ApiError::conflict(
            umuryango_i18n::t(user.locale, "settings.devices_error_invalid"),
            user.locale,
        ));
    }

    let platform = normalize_platform(&payload.platform);
    let locale = payload
        .locale
        .as_deref()
        .map(Locale::from_accept_language)
        .unwrap_or(user.locale);

    sqlx::query(
        r#"
        INSERT INTO device_push_tokens (
            id, user_id, platform, token, locale, hide_balances_on_lock_screen, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, NOW())
        ON CONFLICT (token) DO UPDATE SET
            user_id = excluded.user_id,
            platform = excluded.platform,
            locale = excluded.locale,
            hide_balances_on_lock_screen = excluded.hide_balances_on_lock_screen,
            updated_at = NOW()
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(user.user_id)
    .bind(platform)
    .bind(token)
    .bind(locale.as_str())
    .bind(payload.hide_balances_on_lock_screen)
    .execute(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    Ok(HttpResponse::Ok().json(PushTokenStatusResponse {
        status: "registered".to_string(),
    }))
}

/// Remove an Android/device FCM push token on sign-out
#[utoipa::path(
    delete,
    path = "/api/v1/devices/push-token",
    tag = "Auth",
    security(("bearer_auth" = [])),
    request_body = Option<DeletePushTokenRequest>,
    params(
        DeletePushTokenQuery,
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Push token removed", body = PushTokenStatusResponse),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn delete_push_token(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    query: web::Query<DeletePushTokenQuery>,
    payload: Option<web::Json<DeletePushTokenRequest>>,
) -> Result<HttpResponse, ApiError> {
    let token = payload
        .map(|p| p.into_inner().token)
        .or_else(|| query.into_inner().token)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    if let Some(tok) = token {
        sqlx::query(
            r#"
            DELETE FROM device_push_tokens
            WHERE user_id = $1 AND token = $2
            "#,
        )
        .bind(user.user_id)
        .bind(tok)
        .execute(&data.db)
        .await
        .map_err(|e| ApiError::database(e, user.locale))?;
    } else {
        sqlx::query(
            r#"
            DELETE FROM device_push_tokens
            WHERE user_id = $1
            "#,
        )
        .bind(user.user_id)
        .execute(&data.db)
        .await
        .map_err(|e| ApiError::database(e, user.locale))?;
    }

    Ok(HttpResponse::Ok().json(PushTokenStatusResponse {
        status: "removed".to_string(),
    }))
}
