use actix_web::{HttpResponse, web};
use chrono::{Duration, NaiveDate, Utc};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use umuryango_i18n::Locale;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::error::{ApiError, LocalizedErrorResponse};
use crate::handlers::auth::{
    AuthResponse, AuthUserRecord, load_auth_response_for_user, normalize_phone,
};
use crate::middleware::RequestLocale;
use crate::state::{
    AppState, GoogleOAuthConfig, GoogleOAuthSessionEntry, GoogleOAuthSessionStatus,
    GoogleProfilePrefill,
};

#[derive(Debug, Deserialize, ToSchema)]
pub struct CheckPhonePayload {
    #[schema(example = "+250788123456")]
    pub phone: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CheckPhoneResponse {
    pub exists: bool,
    #[schema(example = "+250788123456")]
    pub normalized_phone: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct GoogleStartPayload {
    pub preferred_locale: Option<Locale>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct GoogleStartResponse {
    pub auth_url: String,
    pub state: String,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct GoogleCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct GooglePollQuery {
    pub state: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct GooglePollResponse {
    pub status: String,
    #[serde(default)]
    pub auth: Option<AuthResponse>,
    #[serde(default)]
    pub is_new_account: bool,
    #[serde(default)]
    pub needs_registration: bool,
    #[serde(default)]
    pub google_profile: Option<GoogleProfilePrefill>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GoogleSignupClaims {
    pub typ: String,
    pub sub: String,
    pub email: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    pub exp: usize,
}

pub(crate) fn create_google_signup_token(
    google_id: &str,
    email: Option<&str>,
    avatar_url: Option<&str>,
    secret: &str,
) -> Result<String, jsonwebtoken::errors::Error> {
    let expiration = Utc::now() + Duration::minutes(30);
    let claims = GoogleSignupClaims {
        typ: "google_signup".to_string(),
        sub: google_id.to_string(),
        email: email.map(str::to_string),
        avatar_url: avatar_url
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        exp: expiration.timestamp() as usize,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
}

pub(crate) fn decode_google_signup_token(
    token: &str,
    secret: &str,
) -> Result<GoogleSignupClaims, jsonwebtoken::errors::Error> {
    let data = decode::<GoogleSignupClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )?;
    if data.claims.typ != "google_signup" || data.claims.sub.trim().is_empty() {
        return Err(jsonwebtoken::errors::ErrorKind::InvalidToken.into());
    }
    Ok(data.claims)
}

#[derive(Debug, Deserialize)]
struct GoogleTokenResponse {
    access_token: String,
}

#[derive(Debug, Deserialize)]
struct GoogleUserInfo {
    sub: String,
    email: Option<String>,
    name: Option<String>,
    given_name: Option<String>,
    family_name: Option<String>,
    picture: Option<String>,
}

fn clean_non_empty(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn extract_google_display_name(info: &GoogleUserInfo) -> String {
    if let Some(full) = clean_non_empty(info.name.as_deref()) {
        return full;
    }
    let given = clean_non_empty(info.given_name.as_deref());
    let family = clean_non_empty(info.family_name.as_deref());
    match (given, family) {
        (Some(g), Some(f)) => format!("{g} {f}"),
        (Some(g), None) => g,
        (None, Some(f)) => f,
        (None, None) => String::new(),
    }
}

enum GoogleCallbackOutcome {
    Authenticated(AuthResponse),
    NeedsRegistration(GoogleProfilePrefill),
}

enum OAuthHtmlOutcome {
    SignInSuccess,
    NeedsRegistration,
    Failed,
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", byte));
            }
        }
    }
    out
}

pub fn build_google_authorize_url(config: &GoogleOAuthConfig, state: &str) -> String {
    format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope={}&state={}&access_type=offline&prompt=select_account",
        percent_encode(&config.client_id),
        percent_encode(&config.redirect_uri),
        percent_encode("openid email profile"),
        percent_encode(state),
    )
}

fn prune_stale_oauth_sessions(state: &AppState) {
    let cutoff = Utc::now() - Duration::minutes(15);
    state
        .google_oauth_sessions
        .retain(|_, entry| entry.created_at > cutoff);
}

fn oauth_html_page(locale: Locale, outcome: OAuthHtmlOutcome, detail: &str) -> HttpResponse {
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

/// Check if an account already exists for the supplied phone number
#[utoipa::path(
    post,
    path = "/api/v1/auth/check-phone",
    tag = "Auth",
    request_body = CheckPhonePayload,
    params(
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Phone existence result", body = CheckPhoneResponse),
        (status = 409, description = "Missing or invalid phone number", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn check_phone(
    data: web::Data<AppState>,
    locale: RequestLocale,
    payload: web::Json<CheckPhonePayload>,
) -> Result<HttpResponse, ApiError> {
    let loc = locale.0;
    let raw = payload.phone.trim();
    if raw.is_empty() {
        return Err(ApiError::conflict(
            umuryango_i18n::t(loc, "auth.phone_required"),
            loc,
        ));
    }

    let normalized_phone = normalize_phone(raw);
    let local_phone = normalized_phone
        .strip_prefix("+250")
        .map(|rest| format!("0{rest}"));
    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM users WHERE phone = $1 OR phone = $2 OR ($3::TEXT IS NOT NULL AND phone = $3))",
    )
    .bind(&normalized_phone)
    .bind(raw)
    .bind(local_phone)
    .fetch_one(&data.db)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    Ok(HttpResponse::Ok().json(CheckPhoneResponse {
        exists,
        normalized_phone,
    }))
}

/// Begin Google OAuth 2.0 browser sign-in flow and return the authorization URL + polling state token
#[utoipa::path(
    post,
    path = "/api/v1/auth/google/start",
    tag = "Auth",
    request_body = GoogleStartPayload,
    params(
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "OAuth start URL generated", body = GoogleStartResponse),
        (status = 409, description = "Google OAuth not configured", body = LocalizedErrorResponse)
    )
)]
pub async fn google_start(
    data: web::Data<AppState>,
    locale: RequestLocale,
    payload: web::Json<GoogleStartPayload>,
) -> Result<HttpResponse, ApiError> {
    let loc = payload.preferred_locale.unwrap_or(locale.0);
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
            status: GoogleOAuthSessionStatus::Pending,
        },
    );

    let auth_url = build_google_authorize_url(config, &state);
    Ok(HttpResponse::Ok().json(GoogleStartResponse { auth_url, state }))
}

async fn resolve_google_user(
    db: &PgPool,
    jwt_secret: &str,
    info: GoogleUserInfo,
    loc: Locale,
) -> Result<GoogleCallbackOutcome, ApiError> {
    #[derive(sqlx::FromRow)]
    struct GoogleUserRow {
        id: Uuid,
        email: Option<String>,
        avatar_url: Option<String>,
        phone: String,
        gender: String,
        birth_date: Option<NaiveDate>,
        full_name: String,
        preferred_locale: String,
        is_active: bool,
        created_at: chrono::DateTime<Utc>,
        updated_at: chrono::DateTime<Utc>,
        google_id: Option<String>,
    }

    let existing = sqlx::query_as::<_, GoogleUserRow>(
        r#"
        SELECT id, email, avatar_url, COALESCE(phone, '') as phone, gender, birth_date, full_name,
               preferred_locale::TEXT as preferred_locale, is_active, created_at, updated_at, google_id
        FROM users
        WHERE google_id = $1
           OR ($2::TEXT IS NOT NULL AND LOWER(email) = LOWER($2))
        LIMIT 1
        "#,
    )
    .bind(&info.sub)
    .bind(&info.email)
    .fetch_optional(db)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    if let Some(row) = existing {
        if !row.is_active {
            let msg = if loc == Locale::Rw {
                "Konti yawe yahagaritswe."
            } else {
                "Your account is disabled."
            };
            return Err(ApiError::forbidden(msg, loc));
        }

        let google_avatar = clean_non_empty(info.picture.as_deref());
        let should_sync_avatar = google_avatar.as_ref().is_some_and(|pic| {
            row.avatar_url.as_deref().is_none_or(|existing_av| {
                let trimmed = existing_av.trim();
                trimmed.is_empty()
                    || (trimmed != pic.as_str() && trimmed.contains("googleusercontent.com"))
            })
        });
        let effective_avatar = if should_sync_avatar {
            google_avatar.clone()
        } else {
            row.avatar_url.clone()
        };

        if row.google_id.as_deref() != Some(info.sub.as_str()) || should_sync_avatar {
            sqlx::query(
                "UPDATE users SET google_id = $1, avatar_url = $2, updated_at = NOW() WHERE id = $3",
            )
            .bind(&info.sub)
            .bind(&effective_avatar)
            .bind(row.id)
            .execute(db)
            .await
            .map_err(|e| ApiError::database(e, loc))?;
        }

        let auth = load_auth_response_for_user(
            db,
            jwt_secret,
            AuthUserRecord {
                id: row.id,
                email: row.email,
                avatar_url: effective_avatar,
                phone: row.phone,
                gender: row.gender,
                birth_date: row.birth_date,
                full_name: row.full_name,
                preferred_locale: row.preferred_locale,
                is_active: row.is_active,
                created_at: row.created_at,
                updated_at: row.updated_at,
            },
            loc,
        )
        .await?;
        return Ok(GoogleCallbackOutcome::Authenticated(auth));
    }

    let display_name = extract_google_display_name(&info);
    let avatar_url = clean_non_empty(info.picture.as_deref());

    let google_signup_token = create_google_signup_token(
        &info.sub,
        info.email.as_deref(),
        avatar_url.as_deref(),
        jwt_secret,
    )
    .map_err(|e| ApiError::internal(format!("JWT creation error: {}", e), loc))?;

    Ok(GoogleCallbackOutcome::NeedsRegistration(
        GoogleProfilePrefill {
            full_name: display_name,
            email: info.email,
            avatar_url,
            google_signup_token,
        },
    ))
}

/// Google OAuth 2.0 callback handler completing code exchange and signing in the user
#[utoipa::path(
    get,
    path = "/api/v1/auth/google/callback",
    tag = "Auth",
    params(GoogleCallbackQuery),
    responses(
        (status = 200, description = "Google OAuth callback completed"),
        (status = 400, description = "Invalid state or OAuth failure")
    )
)]
pub async fn google_callback(
    data: web::Data<AppState>,
    locale: RequestLocale,
    query: web::Query<GoogleCallbackQuery>,
) -> HttpResponse {
    let Some(state) = query.state.as_deref().filter(|s| !s.is_empty()) else {
        let msg = umuryango_i18n::t(locale.0, "auth.google_auth_failed");
        return oauth_html_page(locale.0, OAuthHtmlOutcome::Failed, &msg);
    };

    let loc = match data.google_oauth_sessions.get(state) {
        Some(entry) => entry.locale,
        None => {
            let msg = umuryango_i18n::t(locale.0, "auth.google_auth_failed");
            return oauth_html_page(locale.0, OAuthHtmlOutcome::Failed, &msg);
        }
    };

    if query.error.is_some() {
        let msg = umuryango_i18n::t(loc, "auth.google_auth_cancelled");
        if let Some(mut entry) = data.google_oauth_sessions.get_mut(state) {
            entry.status = GoogleOAuthSessionStatus::Failed(msg.clone());
        }
        return oauth_html_page(loc, OAuthHtmlOutcome::Failed, &msg);
    }

    let Some(code) = query.code.as_deref().filter(|c| !c.is_empty()) else {
        let msg = umuryango_i18n::t(loc, "auth.google_auth_failed");
        if let Some(mut entry) = data.google_oauth_sessions.get_mut(state) {
            entry.status = GoogleOAuthSessionStatus::Failed(msg.clone());
        }
        return oauth_html_page(loc, OAuthHtmlOutcome::Failed, &msg);
    };

    let Some(ref config) = data.google_oauth else {
        let msg = umuryango_i18n::t(loc, "auth.google_auth_not_configured");
        if let Some(mut entry) = data.google_oauth_sessions.get_mut(state) {
            entry.status = GoogleOAuthSessionStatus::Failed(msg.clone());
        }
        return oauth_html_page(loc, OAuthHtmlOutcome::Failed, &msg);
    };

    let token_resp = data
        .http_client
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("code", code),
            ("client_id", config.client_id.as_str()),
            ("client_secret", config.client_secret.as_str()),
            ("redirect_uri", config.redirect_uri.as_str()),
            ("grant_type", "authorization_code"),
        ])
        .send()
        .await;

    let token = match token_resp {
        Ok(resp) if resp.status().is_success() => match resp.json::<GoogleTokenResponse>().await {
            Ok(parsed) => parsed.access_token,
            Err(_) => {
                let msg = umuryango_i18n::t(loc, "auth.google_auth_failed");
                if let Some(mut entry) = data.google_oauth_sessions.get_mut(state) {
                    entry.status = GoogleOAuthSessionStatus::Failed(msg.clone());
                }
                return oauth_html_page(loc, OAuthHtmlOutcome::Failed, &msg);
            }
        },
        _ => {
            let msg = umuryango_i18n::t(loc, "auth.google_auth_failed");
            if let Some(mut entry) = data.google_oauth_sessions.get_mut(state) {
                entry.status = GoogleOAuthSessionStatus::Failed(msg.clone());
            }
            return oauth_html_page(loc, OAuthHtmlOutcome::Failed, &msg);
        }
    };

    let userinfo_resp = data
        .http_client
        .get("https://openidconnect.googleapis.com/v1/userinfo")
        .bearer_auth(&token)
        .send()
        .await;

    let user_info = match userinfo_resp {
        Ok(resp) if resp.status().is_success() => match resp.json::<GoogleUserInfo>().await {
            Ok(info) => info,
            Err(_) => {
                let msg = umuryango_i18n::t(loc, "auth.google_auth_failed");
                if let Some(mut entry) = data.google_oauth_sessions.get_mut(state) {
                    entry.status = GoogleOAuthSessionStatus::Failed(msg.clone());
                }
                return oauth_html_page(loc, OAuthHtmlOutcome::Failed, &msg);
            }
        },
        _ => {
            let msg = umuryango_i18n::t(loc, "auth.google_auth_failed");
            if let Some(mut entry) = data.google_oauth_sessions.get_mut(state) {
                entry.status = GoogleOAuthSessionStatus::Failed(msg.clone());
            }
            return oauth_html_page(loc, OAuthHtmlOutcome::Failed, &msg);
        }
    };

    match resolve_google_user(&data.db, &data.jwt_secret, user_info, loc).await {
        Ok(GoogleCallbackOutcome::Authenticated(auth)) => {
            if let Some(mut entry) = data.google_oauth_sessions.get_mut(state) {
                entry.status = GoogleOAuthSessionStatus::Completed {
                    auth,
                    is_new_account: false,
                };
            }
            oauth_html_page(loc, OAuthHtmlOutcome::SignInSuccess, "")
        }
        Ok(GoogleCallbackOutcome::NeedsRegistration(prefill)) => {
            if let Some(mut entry) = data.google_oauth_sessions.get_mut(state) {
                entry.status = GoogleOAuthSessionStatus::NeedsRegistration(prefill);
            }
            oauth_html_page(loc, OAuthHtmlOutcome::NeedsRegistration, "")
        }
        Err(err) => {
            let msg = match &err.kind {
                crate::error::ApiErrorKind::Forbidden(m) => m.clone(),
                _ => umuryango_i18n::t(loc, "auth.google_auth_failed"),
            };
            if let Some(mut entry) = data.google_oauth_sessions.get_mut(state) {
                entry.status = GoogleOAuthSessionStatus::Failed(msg.clone());
            }
            oauth_html_page(loc, OAuthHtmlOutcome::Failed, &msg)
        }
    }
}

/// Poll Google OAuth 2.0 sign-in progress using the `state` token returned by `/auth/google/start`
#[utoipa::path(
    get,
    path = "/api/v1/auth/google/poll",
    tag = "Auth",
    params(GooglePollQuery),
    responses(
        (status = 200, description = "Current OAuth session status", body = GooglePollResponse),
        (status = 404, description = "Unknown or expired OAuth state", body = LocalizedErrorResponse)
    )
)]
pub async fn google_poll(
    data: web::Data<AppState>,
    locale: RequestLocale,
    query: web::Query<GooglePollQuery>,
) -> Result<HttpResponse, ApiError> {
    let key = query.state.trim();
    let status_snapshot = data
        .google_oauth_sessions
        .get(key)
        .map(|entry| entry.status.clone())
        .ok_or_else(|| ApiError::not_found(locale.0))?;

    match status_snapshot {
        GoogleOAuthSessionStatus::Pending => Ok(HttpResponse::Ok().json(GooglePollResponse {
            status: "pending".to_string(),
            auth: None,
            is_new_account: false,
            needs_registration: false,
            google_profile: None,
            error: None,
        })),
        GoogleOAuthSessionStatus::Completed {
            auth,
            is_new_account,
        } => {
            data.google_oauth_sessions.remove(key);
            Ok(HttpResponse::Ok().json(GooglePollResponse {
                status: "completed".to_string(),
                auth: Some(auth),
                is_new_account,
                needs_registration: false,
                google_profile: None,
                error: None,
            }))
        }
        GoogleOAuthSessionStatus::NeedsRegistration(prefill) => {
            data.google_oauth_sessions.remove(key);
            Ok(HttpResponse::Ok().json(GooglePollResponse {
                status: "needs_registration".to_string(),
                auth: None,
                is_new_account: false,
                needs_registration: true,
                google_profile: Some(prefill),
                error: None,
            }))
        }
        GoogleOAuthSessionStatus::Failed(err) => {
            data.google_oauth_sessions.remove(key);
            Ok(HttpResponse::Ok().json(GooglePollResponse {
                status: "failed".to_string(),
                auth: None,
                is_new_account: false,
                needs_registration: false,
                google_profile: None,
                error: Some(err),
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::{App, test as actix_test};
    use sqlx::postgres::PgPoolOptions;

    fn dummy_state(google_oauth: Option<GoogleOAuthConfig>) -> AppState {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://postgres:postgres@localhost:5432/umuryango_test")
            .expect("lazy pool");
        AppState::new(
            pool,
            "test_secret".to_string(),
            "http://localhost:3000".to_string(),
        )
        .with_google_oauth(google_oauth)
    }

    #[test]
    fn builds_encoded_google_authorize_url() {
        let cfg = GoogleOAuthConfig {
            client_id: "399841432122-abc.apps.googleusercontent.com".to_string(),
            client_secret: "secret".to_string(),
            redirect_uri: "http://localhost:4433/api/v1/auth/google/callback".to_string(),
        };
        let url = build_google_authorize_url(&cfg, "state_123");
        assert!(url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
        assert!(url.contains("client_id=399841432122-abc.apps.googleusercontent.com"));
        assert!(url.contains(
            "redirect_uri=http%3A%2F%2Flocalhost%3A4433%2Fapi%2Fv1%2Fauth%2Fgoogle%2Fcallback"
        ));
        assert!(url.contains("scope=openid%20email%20profile"));
        assert!(url.contains("state=state_123"));
    }

    #[test]
    fn google_signup_token_round_trips() {
        let token = create_google_signup_token(
            "google-sub-123",
            Some("bruno@gmail.com"),
            Some("https://lh3.googleusercontent.com/a/bruno"),
            "secret_key",
        )
        .expect("create google signup token");
        let claims =
            decode_google_signup_token(&token, "secret_key").expect("decode google signup token");
        assert_eq!(claims.typ, "google_signup");
        assert_eq!(claims.sub, "google-sub-123");
        assert_eq!(claims.email.as_deref(), Some("bruno@gmail.com"));
        assert_eq!(
            claims.avatar_url.as_deref(),
            Some("https://lh3.googleusercontent.com/a/bruno")
        );
        assert!(decode_google_signup_token(&token, "wrong_secret").is_err());
    }

    #[test]
    fn extracts_google_display_name_with_fallbacks() {
        let full = GoogleUserInfo {
            sub: "1".into(),
            email: None,
            name: Some("  Bruno Hapiman ".into()),
            given_name: Some("Bruno".into()),
            family_name: Some("Hapiman".into()),
            picture: None,
        };
        assert_eq!(extract_google_display_name(&full), "Bruno Hapiman");

        let split = GoogleUserInfo {
            sub: "2".into(),
            email: None,
            name: Some("   ".into()),
            given_name: Some("Bruno".into()),
            family_name: Some("Hapiman".into()),
            picture: None,
        };
        assert_eq!(extract_google_display_name(&split), "Bruno Hapiman");

        let given_only = GoogleUserInfo {
            sub: "3".into(),
            email: None,
            name: None,
            given_name: Some("Bruno".into()),
            family_name: None,
            picture: None,
        };
        assert_eq!(extract_google_display_name(&given_only), "Bruno");
    }

    #[actix_web::test]
    async fn google_start_requires_configuration() {
        let state = web::Data::new(dummy_state(None));
        let app = actix_test::init_service(
            App::new()
                .app_data(state)
                .route("/api/v1/auth/google/start", web::post().to(google_start)),
        )
        .await;

        let req = actix_test::TestRequest::post()
            .uri("/api/v1/auth/google/start")
            .set_json(serde_json::json!({ "preferred_locale": "en" }))
            .to_request();
        let resp = actix_test::call_service(&app, req).await;
        assert_eq!(resp.status(), 409);
    }

    #[actix_web::test]
    async fn google_start_and_poll_lifecycle() {
        let cfg = GoogleOAuthConfig {
            client_id: "client-123".to_string(),
            client_secret: "secret-456".to_string(),
            redirect_uri: "http://localhost:4433/api/v1/auth/google/callback".to_string(),
        };
        let state = web::Data::new(dummy_state(Some(cfg)));
        let app = actix_test::init_service(
            App::new()
                .app_data(state.clone())
                .route("/api/v1/auth/google/start", web::post().to(google_start))
                .route("/api/v1/auth/google/poll", web::get().to(google_poll))
                .route(
                    "/api/v1/auth/google/callback",
                    web::get().to(google_callback),
                ),
        )
        .await;

        let start_req = actix_test::TestRequest::post()
            .uri("/api/v1/auth/google/start")
            .set_json(serde_json::json!({ "preferred_locale": "en" }))
            .to_request();
        let start_resp: GoogleStartResponse =
            actix_test::call_and_read_body_json(&app, start_req).await;
        assert!(start_resp.auth_url.contains("client_id=client-123"));
        assert!(!start_resp.state.is_empty());

        let poll_pending_req = actix_test::TestRequest::get()
            .uri(&format!(
                "/api/v1/auth/google/poll?state={}",
                start_resp.state
            ))
            .to_request();
        let poll_pending: GooglePollResponse =
            actix_test::call_and_read_body_json(&app, poll_pending_req).await;
        assert_eq!(poll_pending.status, "pending");

        let cancel_req = actix_test::TestRequest::get()
            .uri(&format!(
                "/api/v1/auth/google/callback?state={}&error=access_denied",
                start_resp.state
            ))
            .to_request();
        let cancel_resp = actix_test::call_service(&app, cancel_req).await;
        assert_eq!(cancel_resp.status(), 400);

        let poll_failed_req = actix_test::TestRequest::get()
            .uri(&format!(
                "/api/v1/auth/google/poll?state={}",
                start_resp.state
            ))
            .to_request();
        let poll_failed: GooglePollResponse =
            actix_test::call_and_read_body_json(&app, poll_failed_req).await;
        assert_eq!(poll_failed.status, "failed");
        assert!(poll_failed.error.is_some());

        // Consumed after failed read -> 404
        let poll_missing_req = actix_test::TestRequest::get()
            .uri(&format!(
                "/api/v1/auth/google/poll?state={}",
                start_resp.state
            ))
            .to_request();
        let poll_missing = actix_test::call_service(&app, poll_missing_req).await;
        assert_eq!(poll_missing.status(), 404);
    }

    #[actix_web::test]
    async fn google_poll_returns_needs_registration_prefill() {
        let cfg = GoogleOAuthConfig {
            client_id: "client-123".to_string(),
            client_secret: "secret-456".to_string(),
            redirect_uri: "http://localhost:4433/api/v1/auth/google/callback".to_string(),
        };
        let state = web::Data::new(dummy_state(Some(cfg)));
        state.google_oauth_sessions.insert(
            "state-reg-1".to_string(),
            GoogleOAuthSessionEntry {
                locale: Locale::En,
                created_at: Utc::now(),
                status: GoogleOAuthSessionStatus::NeedsRegistration(GoogleProfilePrefill {
                    full_name: "Bruno Hapiman".to_string(),
                    email: Some("bruno@gmail.com".to_string()),
                    avatar_url: Some("https://lh3.googleusercontent.com/a/bruno".to_string()),
                    google_signup_token: "signed-token".to_string(),
                }),
            },
        );
        let app = actix_test::init_service(
            App::new()
                .app_data(state)
                .route("/api/v1/auth/google/poll", web::get().to(google_poll)),
        )
        .await;

        let poll_req = actix_test::TestRequest::get()
            .uri("/api/v1/auth/google/poll?state=state-reg-1")
            .to_request();
        let poll_resp: GooglePollResponse =
            actix_test::call_and_read_body_json(&app, poll_req).await;
        assert_eq!(poll_resp.status, "needs_registration");
        assert!(poll_resp.needs_registration);
        assert!(poll_resp.auth.is_none());
        let profile = poll_resp.google_profile.expect("google profile");
        assert_eq!(profile.full_name, "Bruno Hapiman");
        assert_eq!(profile.email.as_deref(), Some("bruno@gmail.com"));
        assert_eq!(
            profile.avatar_url.as_deref(),
            Some("https://lh3.googleusercontent.com/a/bruno")
        );
        assert_eq!(profile.google_signup_token, "signed-token");
    }
}
