use actix_web::{HttpResponse, web};
use chrono::{Datelike, Utc};
use sqlx::PgPool;
use std::str::FromStr;
use umuryango_core_domain::models::{UpdateProfileRequest, User};
use umuryango_i18n::{Locale, Translator, terms};
use uuid::Uuid;

use crate::avatar::generate_default_avatar_uri;
use crate::birthday_notifications::{
    reset_future_birthday_dispatches_for_user, sync_birthday_notifications_for_user,
};
use crate::error::{ApiError, LocalizedErrorResponse};
use crate::handlers::auth::{
    AuthUserRecord, is_valid_birth_date, normalize_phone, normalize_user_gender,
};
use crate::handlers::auth_oauth::{
    GoogleStartPayload, GoogleStartResponse, GoogleUserInfo, build_google_authorize_url,
    prune_stale_oauth_sessions,
};
use crate::middleware::AuthenticatedUser;
use crate::state::{AppState, GoogleOAuthSessionEntry, GoogleOAuthSessionStatus};

pub(crate) enum OAuthHtmlOutcome {
    SignInSuccess,
    EmailLinkedSuccess,
    NeedsRegistration,
    Failed,
}

pub(crate) fn oauth_html_page(
    locale: Locale,
    outcome: OAuthHtmlOutcome,
    detail: &str,
) -> HttpResponse {
    let (title, heading, subtitle, accent, is_ok) = match outcome {
        OAuthHtmlOutcome::SignInSuccess => {
            if locale == Locale::Rw {
                (
                    "Kwinjira na Google byagenze neza",
                    "MWINJIYE NEZA",
                    "Mushobora gufunga iyi paji mukagaruka muri Familion.",
                    "#2a9d8f",
                    true,
                )
            } else {
                (
                    "Google Sign-In Successful",
                    "SIGN-IN COMPLETE",
                    "You can close this browser tab and return to Familion.",
                    "#2a9d8f",
                    true,
                )
            }
        }
        OAuthHtmlOutcome::EmailLinkedSuccess => {
            if locale == Locale::Rw {
                (
                    "Imeri ya Google yahujwe",
                    "IMERI YAHUJWE NEZA",
                    "Imeri yawe ya Google yahujwe na konti yawe. Subira muri Familion.",
                    "#2a9d8f",
                    true,
                )
            } else {
                (
                    "Google Email Linked",
                    "EMAIL LINKED",
                    "Your Google email has been linked to your account. Return to Familion.",
                    "#2a9d8f",
                    true,
                )
            }
        }
        OAuthHtmlOutcome::NeedsRegistration => {
            if locale == Locale::Rw {
                (
                    "Konti ya Google yemejwe",
                    "RANGIZA KWIYANDIKISHA",
                    "Nta konti isanzwe yabonetse. Subira muri Familion wuzuze intambwe zo gufungura konti.",
                    "#2a9d8f",
                    true,
                )
            } else {
                (
                    "Google Verified",
                    "COMPLETE REGISTRATION",
                    "No existing account was found. Return to Familion to complete your registration steps.",
                    "#2a9d8f",
                    true,
                )
            }
        }
        OAuthHtmlOutcome::Failed => {
            if locale == Locale::Rw {
                (
                    "Kwinjira na Google byanze",
                    "KWINJIRA BYANZE",
                    detail,
                    "#e5383b",
                    false,
                )
            } else {
                (
                    "Google Sign-In Failed",
                    "SIGN-IN FAILED",
                    detail,
                    "#e5383b",
                    false,
                )
            }
        }
    };

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="{lang}">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>{title}</title>
  <style>
    body {{
      margin: 0; min-height: 100vh; display: flex; align-items: center; justify-content: center;
      background: #0b090a; color: #ffffff; font-family: system-ui, -apple-system, sans-serif;
      padding: 24px; box-sizing: border-box;
    }}
    .card {{
      max-width: 420px; width: 100%; background: #161a1d; border: 1px solid #2b292a;
      border-radius: 14px; padding: 28px; text-align: center;
    }}
    .badge {{
      display: inline-block; padding: 6px 12px; border-radius: 999px;
      font-size: 12px; font-weight: 700; letter-spacing: 0.08em;
      background: {accent}22; color: {accent}; border: 1px solid {accent}55;
      margin-bottom: 14px;
    }}
    h1 {{ margin: 0 0 10px; font-size: 20px; letter-spacing: 0.05em; }}
    p {{ margin: 0; color: #b1a7a6; font-size: 14px; line-height: 1.5; }}
  </style>
</head>
<body>
  <div class="card">
    <div class="badge">FAMILION</div>
    <h1>{heading}</h1>
    <p>{subtitle}</p>
  </div>
</body>
</html>"#,
        lang = locale.as_str(),
        title = title,
        heading = heading,
        subtitle = subtitle,
        accent = accent,
    );

    if is_ok {
        HttpResponse::Ok()
            .content_type("text/html; charset=utf-8")
            .body(html)
    } else {
        HttpResponse::BadRequest()
            .content_type("text/html; charset=utf-8")
            .body(html)
    }
}

pub(crate) fn user_from_record(row: AuthUserRecord, fallback_locale: Locale) -> User {
    let user_locale = Locale::from_str(&row.preferred_locale).unwrap_or(fallback_locale);
    let phone_number = if row.phone.trim().is_empty() {
        None
    } else {
        Some(row.phone.clone())
    };
    User {
        id: row.id,
        full_name: row.full_name,
        email: row.email,
        avatar_url: row.avatar_url,
        phone: row.phone,
        phone_number,
        gender: normalize_user_gender(Some(&row.gender)),
        birth_date: row.birth_date,
        preferred_locale: user_locale,
        is_active: row.is_active,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

/// Update authenticated user's profile fields (name, age/birth_date, phone, gender, avatar).
/// Note: Email can ONLY be linked/changed through verified Google OAuth.
#[utoipa::path(
    patch,
    path = "/api/v1/auth/profile",
    tag = "Auth",
    security(("bearer_auth" = [])),
    request_body = UpdateProfileRequest,
    params(
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Updated user profile", body = User),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 409, description = "Validation or duplicate phone conflict", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn update_profile(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    payload: web::Json<UpdateProfileRequest>,
) -> Result<HttpResponse, ApiError> {
    let loc = user.locale;

    let current = sqlx::query_as::<_, AuthUserRecord>(
        r#"
        SELECT id, email, avatar_url, COALESCE(phone, '') as phone, gender, birth_date, full_name,
               preferred_locale::TEXT as preferred_locale, is_active, created_at, updated_at
        FROM users
        WHERE id = $1
        "#,
    )
    .bind(user.user_id)
    .fetch_optional(&data.db)
    .await
    .map_err(|e| ApiError::database(e, loc))?
    .ok_or_else(|| {
        ApiError::unauthorized(
            Translator::t(loc, terms::ERR_INVALID_CREDENTIALS, None),
            loc,
        )
    })?;

    let next_name = match payload.full_name.as_deref() {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err(ApiError::conflict(
                    umuryango_i18n::t(loc, "auth.full_name_required"),
                    loc,
                ));
            }
            trimmed.to_string()
        }
        None => current.full_name,
    };

    let next_birth_date = match payload.birth_date {
        Some(dob) => {
            if !is_valid_birth_date(dob, Utc::now().date_naive()) {
                return Err(ApiError::conflict(
                    umuryango_i18n::t(loc, "auth.dob_invalid"),
                    loc,
                ));
            }
            Some(dob)
        }
        None => current.birth_date,
    };

    let next_gender = match payload.gender.as_deref() {
        Some(raw) => normalize_user_gender(Some(raw)),
        None => normalize_user_gender(Some(&current.gender)),
    };

    let next_phone = match payload.phone.as_deref() {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err(ApiError::conflict(
                    umuryango_i18n::t(loc, "auth.phone_required"),
                    loc,
                ));
            }
            let normalized = normalize_phone(trimmed);
            let digits_count = normalized.chars().filter(|c| c.is_ascii_digit()).count();
            if !(9..=15).contains(&digits_count) {
                return Err(ApiError::conflict(
                    umuryango_i18n::t(loc, "auth.phone_invalid"),
                    loc,
                ));
            }
            let existing = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM users WHERE phone = $1 AND id <> $2",
            )
            .bind(&normalized)
            .bind(user.user_id)
            .fetch_one(&data.db)
            .await
            .map_err(|e| ApiError::database(e, loc))?;
            if existing > 0 {
                return Err(ApiError::conflict(
                    Translator::t(loc, terms::ERR_PHONE_ALREADY_EXISTS, None),
                    loc,
                ));
            }
            normalized
        }
        None => current.phone,
    };

    let next_avatar = if payload.regenerate_avatar {
        let seed = format!("{}-{}", user.user_id, Uuid::new_v4().simple());
        generate_default_avatar_uri(&seed, &next_gender, next_birth_date)
    } else if let Some(ref custom) = payload.avatar_url {
        let trimmed = custom.trim();
        if trimmed.is_empty() {
            current.avatar_url
        } else {
            Some(trimmed.to_string())
        }
    } else {
        current.avatar_url
    };

    let updated = sqlx::query_as::<_, AuthUserRecord>(
        r#"
        UPDATE users
        SET full_name = $1,
            phone = $2,
            gender = $3,
            birth_date = $4,
            avatar_url = $5,
            updated_at = NOW()
        WHERE id = $6
        RETURNING id, email, avatar_url, COALESCE(phone, '') as phone, gender, birth_date, full_name,
                  preferred_locale::TEXT as preferred_locale, is_active, created_at, updated_at
        "#,
    )
    .bind(&next_name)
    .bind(&next_phone)
    .bind(&next_gender)
    .bind(next_birth_date)
    .bind(&next_avatar)
    .bind(user.user_id)
    .fetch_one(&data.db)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    if next_birth_date != current.birth_date {
        reset_future_birthday_dispatches_for_user(&data.db, user.user_id, Utc::now().year()).await;
    }
    if next_birth_date.is_some() {
        sync_birthday_notifications_for_user(&data, user.user_id).await;
    }

    Ok(HttpResponse::Ok().json(user_from_record(updated, loc)))
}

/// Begin authenticated Google OAuth flow to link an email address to the current user
#[utoipa::path(
    post,
    path = "/api/v1/auth/google/link/start",
    tag = "Auth",
    security(("bearer_auth" = [])),
    request_body = GoogleStartPayload,
    params(
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "OAuth start URL generated", body = GoogleStartResponse),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 409, description = "Google OAuth not configured", body = LocalizedErrorResponse)
    )
)]
pub async fn google_link_start(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    payload: web::Json<GoogleStartPayload>,
) -> Result<HttpResponse, ApiError> {
    let loc = payload.preferred_locale.unwrap_or(user.locale);
    prune_stale_oauth_sessions(&data);

    let Some(ref config) = data.google_oauth else {
        return Err(ApiError::conflict(
            umuryango_i18n::t(loc, "auth.google_auth_not_configured"),
            loc,
        ));
    };

    let state = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    data.google_oauth_sessions.insert(
        state.clone(),
        GoogleOAuthSessionEntry {
            locale: loc,
            created_at: Utc::now(),
            link_user_id: Some(user.user_id),
            status: GoogleOAuthSessionStatus::Pending,
        },
    );

    let auth_url = build_google_authorize_url(config, &state);
    Ok(HttpResponse::Ok().json(GoogleStartResponse { auth_url, state }))
}

pub(crate) async fn link_google_email_to_user(
    db: &PgPool,
    target_user_id: Uuid,
    info: GoogleUserInfo,
    loc: Locale,
) -> Result<User, ApiError> {
    let email = info
        .email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or_else(|| {
            ApiError::conflict(umuryango_i18n::t(loc, "auth.google_auth_failed"), loc)
        })?;

    let conflict_id = sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT id
        FROM users
        WHERE id <> $1
          AND (google_id = $2 OR LOWER(email) = LOWER($3))
        LIMIT 1
        "#,
    )
    .bind(target_user_id)
    .bind(&info.sub)
    .bind(&email)
    .fetch_optional(db)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    if conflict_id.is_some() {
        return Err(ApiError::conflict(
            umuryango_i18n::t(loc, "auth.email_already_exists"),
            loc,
        ));
    }

    let google_avatar = info
        .picture
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let updated = sqlx::query_as::<_, AuthUserRecord>(
        r#"
        UPDATE users
        SET google_id = $1,
            email = $2,
            avatar_url = CASE
                WHEN COALESCE(TRIM(avatar_url), '') = '' AND $3::TEXT IS NOT NULL THEN $3
                ELSE avatar_url
            END,
            updated_at = NOW()
        WHERE id = $4
        RETURNING id, email, avatar_url, COALESCE(phone, '') as phone, gender, birth_date, full_name,
                  preferred_locale::TEXT as preferred_locale, is_active, created_at, updated_at
        "#,
    )
    .bind(&info.sub)
    .bind(&email)
    .bind(&google_avatar)
    .bind(target_user_id)
    .fetch_optional(db)
    .await
    .map_err(|e| ApiError::database(e, loc))?
    .ok_or_else(|| ApiError::not_found(loc))?;

    Ok(user_from_record(updated, loc))
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::{App, test as actix_test};
    use sqlx::postgres::PgPoolOptions;

    #[actix_web::test]
    async fn google_link_start_requires_auth_and_config() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://postgres:postgres@localhost:5432/umuryango_test")
            .expect("lazy pool");
        let state = web::Data::new(AppState::new(
            pool,
            "test_secret".to_string(),
            "http://localhost:3000".to_string(),
        ));
        let app = actix_test::init_service(App::new().app_data(state).route(
            "/api/v1/auth/google/link/start",
            web::post().to(google_link_start),
        ))
        .await;

        let req = actix_test::TestRequest::post()
            .uri("/api/v1/auth/google/link/start")
            .set_json(serde_json::json!({ "preferred_locale": "en" }))
            .to_request();
        let resp = actix_test::call_service(&app, req).await;
        assert_eq!(resp.status(), 401);
    }

    #[test]
    fn oauth_html_page_supports_email_linked_outcome() {
        let resp = oauth_html_page(Locale::En, OAuthHtmlOutcome::EmailLinkedSuccess, "");
        assert_eq!(resp.status(), 200);
        let resp_rw = oauth_html_page(Locale::Rw, OAuthHtmlOutcome::EmailLinkedSuccess, "");
        assert_eq!(resp_rw.status(), 200);
    }
}
