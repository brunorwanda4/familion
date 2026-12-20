use actix_web::{HttpResponse, web};
use chrono::{Duration, NaiveDate, Utc};
use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use serde::{Deserialize, Deserializer, Serialize};
use std::str::FromStr;
use umuryango_core_domain::models::User;
use umuryango_i18n::Locale;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::error::{ApiError, LocalizedErrorResponse};
use crate::handlers::auth::{
    AuthResponse, AuthUserRecord, load_auth_response_for_user, normalize_user_gender,
    resolve_registration_avatar,
};
use crate::handlers::auth_oauth::{GoogleUserInfo, clean_non_empty, extract_google_display_name};
use crate::handlers::profile::link_google_email_to_user;
use crate::middleware::{AuthenticatedUser, RequestLocale, create_jwt};
use crate::state::{AppState, CachedGoogleJwks};

const GOOGLE_JWKS_URL: &str = "https://www.googleapis.com/oauth2/v3/certs";
const GOOGLE_JWKS_TTL_MINUTES: i64 = 60;

#[derive(Debug, Deserialize, ToSchema)]
pub struct GoogleMobileAuthPayload {
    pub id_token: String,
    #[serde(default)]
    pub preferred_locale: Option<Locale>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct GoogleMobileConfigResponse {
    #[schema(example = "399841432122-abc.apps.googleusercontent.com")]
    pub web_client_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GoogleIdTokenClaims {
    pub sub: String,
    pub iss: String,
    pub aud: String,
    pub exp: usize,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default, deserialize_with = "deserialize_opt_bool_flexible")]
    pub email_verified: Option<bool>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub given_name: Option<String>,
    #[serde(default)]
    pub family_name: Option<String>,
    #[serde(default)]
    pub picture: Option<String>,
}

fn deserialize_opt_bool_flexible<'de, D>(deserializer: D) -> Result<Option<bool>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum BoolOrString {
        Bool(bool),
        Str(String),
    }

    match Option::<BoolOrString>::deserialize(deserializer)? {
        None => Ok(None),
        Some(BoolOrString::Bool(v)) => Ok(Some(v)),
        Some(BoolOrString::Str(s)) => match s.trim().to_ascii_lowercase().as_str() {
            "true" => Ok(Some(true)),
            "false" => Ok(Some(false)),
            _ => Err(serde::de::Error::custom("invalid boolean string")),
        },
    }
}

#[derive(Debug)]
pub(crate) enum VerifyTokenFailure {
    MissingKeyInSet,
    Invalid(ApiError),
}

fn invalid_token_error(loc: Locale) -> ApiError {
    ApiError::unauthorized(
        umuryango_i18n::t(loc, "auth.google_auth_invalid_token"),
        loc,
    )
}

pub(crate) fn verify_google_id_token_with_jwks(
    id_token: &str,
    expected_client_id: &str,
    jwks: &JwkSet,
    loc: Locale,
) -> Result<GoogleIdTokenClaims, VerifyTokenFailure> {
    let header = decode_header(id_token)
        .map_err(|_| VerifyTokenFailure::Invalid(invalid_token_error(loc)))?;

    if header.alg != Algorithm::RS256 {
        return Err(VerifyTokenFailure::Invalid(invalid_token_error(loc)));
    }

    let Some(kid) = header.kid.as_deref() else {
        return Err(VerifyTokenFailure::Invalid(invalid_token_error(loc)));
    };

    let Some(jwk) = jwks.find(kid) else {
        return Err(VerifyTokenFailure::MissingKeyInSet);
    };

    let decoding_key = DecodingKey::from_jwk(jwk)
        .map_err(|_| VerifyTokenFailure::Invalid(invalid_token_error(loc)))?;

    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_audience(&[expected_client_id]);
    validation.set_issuer(&["https://accounts.google.com", "accounts.google.com"]);
    validation.validate_exp = true;

    let token_data = decode::<GoogleIdTokenClaims>(id_token, &decoding_key, &validation)
        .map_err(|_| VerifyTokenFailure::Invalid(invalid_token_error(loc)))?;

    let claims = token_data.claims;
    if claims.sub.trim().is_empty() || claims.email_verified == Some(false) {
        return Err(VerifyTokenFailure::Invalid(invalid_token_error(loc)));
    }

    Ok(claims)
}

async fn get_or_refresh_google_jwks(
    state: &AppState,
    force_refresh: bool,
    loc: Locale,
) -> Result<JwkSet, ApiError> {
    if !force_refresh {
        let guard = state.google_jwks_cache.read().await;
        if let Some(cached) = guard.as_ref()
            && Utc::now() - cached.fetched_at < Duration::minutes(GOOGLE_JWKS_TTL_MINUTES)
        {
            return Ok(cached.keys.clone());
        }
    }

    let resp = state
        .http_client
        .get(GOOGLE_JWKS_URL)
        .send()
        .await
        .map_err(|e| ApiError::internal(format!("Failed to fetch Google JWKS: {e}"), loc))?;

    if !resp.status().is_success() {
        return Err(ApiError::internal(
            format!("Google JWKS endpoint returned HTTP {}", resp.status()),
            loc,
        ));
    }

    let jwks = resp
        .json::<JwkSet>()
        .await
        .map_err(|e| ApiError::internal(format!("Invalid Google JWKS payload: {e}"), loc))?;

    let mut guard = state.google_jwks_cache.write().await;
    *guard = Some(CachedGoogleJwks {
        keys: jwks.clone(),
        fetched_at: Utc::now(),
    });
    Ok(jwks)
}

async fn verify_google_id_token(
    state: &AppState,
    id_token: &str,
    expected_client_id: &str,
    loc: Locale,
) -> Result<GoogleIdTokenClaims, ApiError> {
    let jwks = get_or_refresh_google_jwks(state, false, loc).await?;
    match verify_google_id_token_with_jwks(id_token, expected_client_id, &jwks, loc) {
        Ok(claims) => Ok(claims),
        Err(VerifyTokenFailure::MissingKeyInSet) => {
            let refreshed = get_or_refresh_google_jwks(state, true, loc).await?;
            verify_google_id_token_with_jwks(id_token, expected_client_id, &refreshed, loc).map_err(
                |failure| match failure {
                    VerifyTokenFailure::MissingKeyInSet => invalid_token_error(loc),
                    VerifyTokenFailure::Invalid(err) => err,
                },
            )
        }
        Err(VerifyTokenFailure::Invalid(err)) => Err(err),
    }
}

fn resolve_mobile_display_name(claims: &GoogleIdTokenClaims, email: Option<&str>) -> String {
    let info = GoogleUserInfo {
        sub: claims.sub.clone(),
        email: claims.email.clone(),
        name: claims.name.clone(),
        given_name: claims.given_name.clone(),
        family_name: claims.family_name.clone(),
        picture: claims.picture.clone(),
    };
    let extracted = extract_google_display_name(&info);
    if !extracted.trim().is_empty() {
        return extracted;
    }
    if let Some(addr) = email
        && let Some((local_part, _)) = addr.split_once('@')
        && !local_part.trim().is_empty()
    {
        return local_part.trim().to_string();
    }
    "Familion User".to_string()
}

/// Expose the public Google OAuth Web Client ID required by Android Credential Manager
#[utoipa::path(
    get,
    path = "/api/v1/auth/google/mobile/config",
    tag = "Auth",
    params(
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Public Google Web Client ID", body = GoogleMobileConfigResponse),
        (status = 409, description = "Google OAuth not configured", body = LocalizedErrorResponse)
    )
)]
pub async fn google_mobile_config(
    data: web::Data<AppState>,
    locale: RequestLocale,
) -> Result<HttpResponse, ApiError> {
    let loc = locale.0;
    let Some(web_client_id) = data.effective_google_web_client_id() else {
        return Err(ApiError::conflict(
            umuryango_i18n::t(loc, "auth.google_auth_not_configured"),
            loc,
        ));
    };

    Ok(HttpResponse::Ok().json(GoogleMobileConfigResponse {
        web_client_id: web_client_id.to_string(),
    }))
}

/// Verify an Android Google Credential Manager `id_token`, sign in or create the account, and return JWT session
#[utoipa::path(
    post,
    path = "/api/v1/auth/google/mobile",
    tag = "Auth",
    request_body = GoogleMobileAuthPayload,
    params(
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Authenticated via Google mobile ID token", body = AuthResponse),
        (status = 401, description = "Invalid or expired Google ID token", body = LocalizedErrorResponse),
        (status = 403, description = "Account disabled", body = LocalizedErrorResponse),
        (status = 409, description = "Google OAuth not configured", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn google_mobile_auth(
    data: web::Data<AppState>,
    locale: RequestLocale,
    payload: web::Json<GoogleMobileAuthPayload>,
) -> Result<HttpResponse, ApiError> {
    let loc = payload.preferred_locale.unwrap_or(locale.0);

    let Some(expected_client_id) = data.effective_google_web_client_id() else {
        return Err(ApiError::conflict(
            umuryango_i18n::t(loc, "auth.google_auth_not_configured"),
            loc,
        ));
    };

    let id_token = payload.id_token.trim();
    if id_token.is_empty() {
        return Err(invalid_token_error(loc));
    }

    let claims = verify_google_id_token(&data, id_token, expected_client_id, loc).await?;
    let clean_sub = claims.sub.trim().to_string();
    let clean_email = clean_non_empty(claims.email.as_deref());
    let google_avatar = clean_non_empty(claims.picture.as_deref());

    #[derive(sqlx::FromRow)]
    struct MobileGoogleUserRow {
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

    let existing = sqlx::query_as::<_, MobileGoogleUserRow>(
        r#"
        SELECT id, email, avatar_url, COALESCE(phone, '') as phone, gender, birth_date, full_name,
               preferred_locale::TEXT as preferred_locale, is_active, created_at, updated_at, google_id
        FROM users
        WHERE google_id = $1
           OR ($2::TEXT IS NOT NULL AND LOWER(email) = LOWER($2))
        LIMIT 1
        "#,
    )
    .bind(&clean_sub)
    .bind(&clean_email)
    .fetch_optional(&data.db)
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
        let effective_email = row.email.clone().or(clean_email);
        let needs_email_sync = row.email.is_none() && effective_email.is_some();

        if row.google_id.as_deref() != Some(clean_sub.as_str())
            || should_sync_avatar
            || needs_email_sync
        {
            sqlx::query(
                "UPDATE users SET google_id = $1, email = $2, avatar_url = $3, updated_at = NOW() WHERE id = $4",
            )
            .bind(&clean_sub)
            .bind(&effective_email)
            .bind(&effective_avatar)
            .bind(row.id)
            .execute(&data.db)
            .await
            .map_err(|e| ApiError::database(e, loc))?;
        }

        let auth = load_auth_response_for_user(
            &data.db,
            &data.jwt_secret,
            AuthUserRecord {
                id: row.id,
                email: effective_email,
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

        return Ok(HttpResponse::Ok().json(auth));
    }

    let user_id = Uuid::new_v4();
    let now = Utc::now();
    let display_name = resolve_mobile_display_name(&claims, clean_email.as_deref());
    let gender_val = normalize_user_gender(None);
    let effective_avatar =
        resolve_registration_avatar(google_avatar.as_deref(), None, user_id, &gender_val, None);

    let mut tx = data
        .db
        .begin()
        .await
        .map_err(|e| ApiError::database(e, loc))?;

    sqlx::query(
        r#"
        INSERT INTO users (id, email, phone, google_id, avatar_url, full_name, gender, birth_date, password_hash, preferred_locale, is_active, created_at, updated_at)
        VALUES ($1, $2, NULL, $3, $4, $5, $6, NULL, NULL, $7::app_locale, TRUE, $8, $8)
        "#,
    )
    .bind(user_id)
    .bind(&clean_email)
    .bind(&clean_sub)
    .bind(&effective_avatar)
    .bind(&display_name)
    .bind(&gender_val)
    .bind(loc.as_str())
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    let wallet_name = if loc == Locale::Rw {
        "Konti Yanjye Bwite"
    } else {
        "My Personal Wallet"
    };

    sqlx::query(
        r#"
        INSERT INTO wallets (id, scope, user_id, family_id, wallet_type, name, currency, balance, custodian_id, is_active, created_at, updated_at)
        VALUES ($1, 'personal', $2, NULL, 'cash', $3, 'RWF', 0.0000, $2, TRUE, $4, $4)
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(wallet_name)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    tx.commit().await.map_err(|e| ApiError::database(e, loc))?;

    let user_locale = Locale::from_str(loc.as_str()).unwrap_or(loc);
    let token = create_jwt(user_id, user_locale, &data.jwt_secret, 72)
        .map_err(|e| ApiError::internal(format!("JWT creation error: {e}"), loc))?;

    let user = User {
        id: user_id,
        email: clean_email,
        avatar_url: effective_avatar,
        phone: String::new(),
        phone_number: None,
        gender: gender_val,
        birth_date: None,
        full_name: display_name,
        preferred_locale: user_locale,
        is_active: true,
        created_at: now,
        updated_at: now,
    };

    Ok(HttpResponse::Ok().json(AuthResponse {
        token,
        user,
        families: Vec::new(),
        pending_invites: Vec::new(),
        is_new_account: true,
    }))
}

/// Verify an Android Google Credential Manager `id_token` and link that Google email to the authenticated user
#[utoipa::path(
    post,
    path = "/api/v1/auth/google/mobile/link",
    tag = "Auth",
    security(("bearer_auth" = [])),
    request_body = GoogleMobileAuthPayload,
    params(
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Google email linked to authenticated user profile", body = User),
        (status = 401, description = "Unauthorized or invalid Google ID token", body = LocalizedErrorResponse),
        (status = 409, description = "Google OAuth not configured or email already linked to another user", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn google_mobile_link(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    payload: web::Json<GoogleMobileAuthPayload>,
) -> Result<HttpResponse, ApiError> {
    let loc = payload.preferred_locale.unwrap_or(user.locale);

    let Some(expected_client_id) = data.effective_google_web_client_id() else {
        return Err(ApiError::conflict(
            umuryango_i18n::t(loc, "auth.google_auth_not_configured"),
            loc,
        ));
    };

    let id_token = payload.id_token.trim();
    if id_token.is_empty() {
        return Err(invalid_token_error(loc));
    }

    let claims = verify_google_id_token(&data, id_token, expected_client_id, loc).await?;
    let user_info = GoogleUserInfo {
        sub: claims.sub.trim().to_string(),
        email: clean_non_empty(claims.email.as_deref()),
        name: claims.name,
        given_name: claims.given_name,
        family_name: claims.family_name,
        picture: claims.picture,
    };

    let updated_user = link_google_email_to_user(&data.db, user.user_id, user_info, loc).await?;
    Ok(HttpResponse::Ok().json(updated_user))
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::{App, test as actix_test};
    use jsonwebtoken::{EncodingKey, Header, encode};
    use sqlx::postgres::PgPoolOptions;

    const TEST_KID: &str = "test-google-key-1";
    const TEST_CLIENT_ID: &str = "399841432122-test.apps.googleusercontent.com";
    const TEST_JWK_N: &str = "l0oVGDs5tWJSOE1wQjebJQMAbHqJTfe6PvoVMPSjxbacX1kSTaKFlyXS05YOM53ldzgZoWa5X-GBoDdyR9qdLwGqHIkzuavrdC-1SsQdmKlhuzAaosSKTz0rmrZ1mLTtceNwH1jpvAZ54CDXu901KGXumJbx81Hu5UAD7mBaQRjefBc-7XLTj0YHUUmZZmU98uIAmpjnW3KAWBGX5JAFvX_Dh7pVjv7yTfzE9A4V1w0qnXgqrYbrm2DIqdaKlW1mdqReVxoO3lrwczYp5xnoYaouy-QGPlIH991IuvYQQpHy5iHLGZYdHoFgByJNNXmDdHuCm4B9LjtIPv_rQ0EDRw";
    const TEST_JWK_E: &str = "AQAB";
    const TEST_RSA_PRIVATE_PEM: &str = "-----BEGIN PRIVATE KEY-----\n\
MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQCXShUYOzm1YlI4\n\
TXBCN5slAwBseolN97o++hUw9KPFtpxfWRJNooWXJdLTlg4zneV3OBmhZrlf4YGg\n\
N3JH2p0vAaociTO5q+t0L7VKxB2YqWG7MBqixIpPPSuatnWYtO1x43AfWOm8Bnng\n\
INe73TUoZe6YlvHzUe7lQAPuYFpBGN58Fz7tctOPRgdRSZlmZT3y4gCamOdbcoBY\n\
EZfkkAW9f8OHulWO/vJN/MT0DhXXDSqdeCqthuubYMip1oqVbWZ2pF5XGg7eWvBz\n\
NinnGehhqi7L5AY+Ugf33Ui69hBCkfLmIcsZlh0egWAHIk01eYN0e4KbgH0uO0g+\n\
/+tDQQNHAgMBAAECggEAANsmSmhPYnOHeT0Vmlz72kDtmC+LUQR1VSo6GM2m6D/+\n\
cNsCq6t0lmSG5bPu1E5GQEnyJIPTHwlEyqt1perFQpZU/ZYDKRT2yfCugG6ip5H8\n\
dRWHw7hZUKsicNzWcSzuPluQmgTOnHCW8PSOnp1Y/H0IgBbekJy76CfYEy8QDlfm\n\
SW20gvG2NsOvZ+AIpCIyrFQfg8boz43wYu9UOaIwc058/RNtIcdI7Ptp9DLYLsfv\n\
YIu/PDjyptKtrN0VlgdPi7NTgwk5COwuD2BIsTBhzHQDwA374oM35YIHsvxMJBLQ\n\
wwib6SGq5gb+s2wAyPQgmp3yJ4o47ilVOTmiw90CWQKBgQDJHlIBOKqAy0i8U6Ob\n\
b0SREtqx2iGEfadbkbQ5tzr2igpgEHEDO9VVI8pXAdFcC3faewLStsEl9043J13G\n\
Nk7eVeeRcRBa6bLgCpjS5hrJYeAtuc0cd4j5s7vMSgqRoqTRhdmzpV5AEQb0DotI\n\
p1ygzE3uGNDR8njYz7iyni9jeQKBgQDAktEiGsxbLl75JOygFDud5kRlQboO5nr9\n\
g0DWqrACxx4zydcoTZUM7iIivKUp428BVZKamkGLWb+dN2QXerBfKP6yL4MJzWOe\n\
HoLUbw3bWEf3IMUmad0jZTPd/3oTtimIkhM0SDZ2Sbnj6sHn76A9YfWXKqNg302A\n\
py10lvUsvwKBgQCjrrObHt1VuRzXeVLcfDBXyfqHaTqCNCnzEqCVoJSydiJ/kKIJ\n\
ubakdl6FdYtI2GSRQjBIAkksdxwHM1jUqvqBZXT0IArpku3r/XPnoTMH10q2rFNM\n\
6dRnNWqQl2oGoVJ22/MUjHAqwDDijLu7Q8rVa7G5KCU72ZWVD2oIpUl4MQKBgFce\n\
1LA6MXOa0eqjEs4E+UehEhZBGvx8tu2UALRdOg23qWlCii04lBLqdNUERTBjLSgM\n\
X6vD151EeBSXJ5gbsEkM0dUo+35mxgeVxBh5OWqfUMdzst2DDUFjGoj3eHIMelPH\n\
yhpgBQuUpR2AakMUvIiolaPS7WD5BSYL+9uAI+EfAoGAFiav3H4ROhr0dnLROh1b\n\
es7i1K/zWraHAQNG/ql6AoeZBpbe9gxR9QUUtJ18RAKo++LVgqwY46j0bx2dmLsY\n\
fDZZmBwoXCYHE6M5aR6wGO135U70m7hvtkcw4KH9ySWch1Aa/1Ytbapf7GagvG3D\n\
bibQ2UCtQPFjnm1tRK3OLrk=\n\
-----END PRIVATE KEY-----";

    fn dummy_state(web_client_id: Option<&str>) -> AppState {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://postgres:postgres@localhost:5432/umuryango_test")
            .expect("lazy pool");
        AppState::new(
            pool,
            "test_secret".to_string(),
            "http://localhost:3000".to_string(),
        )
        .with_google_oauth(None)
        .with_google_web_client_id(web_client_id.map(str::to_string))
    }

    fn test_jwks() -> JwkSet {
        serde_json::from_value(serde_json::json!({
            "keys": [{
                "kty": "RSA",
                "kid": TEST_KID,
                "use": "sig",
                "alg": "RS256",
                "n": TEST_JWK_N,
                "e": TEST_JWK_E
            }]
        }))
        .expect("parse test JWKS")
    }

    fn sign_test_id_token(claims: &GoogleIdTokenClaims, kid: Option<&str>) -> String {
        let mut header = Header::new(Algorithm::RS256);
        header.kid = kid.map(str::to_string);
        let key = EncodingKey::from_rsa_pem(TEST_RSA_PRIVATE_PEM.as_bytes()).expect("rsa pem");
        encode(&header, claims, &key).expect("encode JWT")
    }

    fn valid_claims(exp_offset_secs: i64) -> GoogleIdTokenClaims {
        GoogleIdTokenClaims {
            sub: "google-mobile-sub-42".to_string(),
            iss: "https://accounts.google.com".to_string(),
            aud: TEST_CLIENT_ID.to_string(),
            exp: (Utc::now().timestamp() + exp_offset_secs) as usize,
            email: Some("mama@gmail.com".to_string()),
            email_verified: Some(true),
            name: Some("Mama Familion".to_string()),
            given_name: Some("Mama".to_string()),
            family_name: Some("Familion".to_string()),
            picture: Some("https://lh3.googleusercontent.com/a/mama".to_string()),
        }
    }

    #[test]
    fn verifies_valid_google_id_token_and_extracts_claims() {
        let jwks = test_jwks();
        let token = sign_test_id_token(&valid_claims(3600), Some(TEST_KID));
        let claims = verify_google_id_token_with_jwks(&token, TEST_CLIENT_ID, &jwks, Locale::En)
            .expect("valid Google ID token should verify");
        assert_eq!(claims.sub, "google-mobile-sub-42");
        assert_eq!(claims.email.as_deref(), Some("mama@gmail.com"));
        assert_eq!(claims.email_verified, Some(true));
        assert_eq!(
            resolve_mobile_display_name(&claims, claims.email.as_deref()),
            "Mama Familion"
        );
    }

    #[test]
    fn rejects_expired_wrong_audience_wrong_issuer_tampered_and_unverified_tokens() {
        let jwks = test_jwks();

        // Expired token
        let expired = sign_test_id_token(&valid_claims(-3600), Some(TEST_KID));
        assert!(matches!(
            verify_google_id_token_with_jwks(&expired, TEST_CLIENT_ID, &jwks, Locale::En),
            Err(VerifyTokenFailure::Invalid(_))
        ));

        // Wrong audience
        let mut wrong_aud = valid_claims(3600);
        wrong_aud.aud = "other-client-id.apps.googleusercontent.com".to_string();
        let wrong_aud_jwt = sign_test_id_token(&wrong_aud, Some(TEST_KID));
        assert!(matches!(
            verify_google_id_token_with_jwks(&wrong_aud_jwt, TEST_CLIENT_ID, &jwks, Locale::En),
            Err(VerifyTokenFailure::Invalid(_))
        ));

        // Wrong issuer
        let mut wrong_iss = valid_claims(3600);
        wrong_iss.iss = "https://evil.example.com".to_string();
        let wrong_iss_jwt = sign_test_id_token(&wrong_iss, Some(TEST_KID));
        assert!(matches!(
            verify_google_id_token_with_jwks(&wrong_iss_jwt, TEST_CLIENT_ID, &jwks, Locale::En),
            Err(VerifyTokenFailure::Invalid(_))
        ));

        // Email explicitly unverified
        let mut unverified = valid_claims(3600);
        unverified.email_verified = Some(false);
        let unverified_jwt = sign_test_id_token(&unverified, Some(TEST_KID));
        assert!(matches!(
            verify_google_id_token_with_jwks(&unverified_jwt, TEST_CLIENT_ID, &jwks, Locale::En),
            Err(VerifyTokenFailure::Invalid(_))
        ));

        // Missing kid -> Invalid
        let no_kid_jwt = sign_test_id_token(&valid_claims(3600), None);
        assert!(matches!(
            verify_google_id_token_with_jwks(&no_kid_jwt, TEST_CLIENT_ID, &jwks, Locale::En),
            Err(VerifyTokenFailure::Invalid(_))
        ));

        // Unknown kid -> triggers MissingKeyInSet retry path
        let rotated_kid_jwt = sign_test_id_token(&valid_claims(3600), Some("rotated-kid"));
        assert!(matches!(
            verify_google_id_token_with_jwks(&rotated_kid_jwt, TEST_CLIENT_ID, &jwks, Locale::En),
            Err(VerifyTokenFailure::MissingKeyInSet)
        ));

        // Tampered signature
        let valid = sign_test_id_token(&valid_claims(3600), Some(TEST_KID));
        let mut parts: Vec<String> = valid.split('.').map(str::to_string).collect();
        let last = parts.last_mut().expect("sig");
        last.push_str("tamper");
        let tampered = parts.join(".");
        assert!(matches!(
            verify_google_id_token_with_jwks(&tampered, TEST_CLIENT_ID, &jwks, Locale::En),
            Err(VerifyTokenFailure::Invalid(_))
        ));
    }

    #[actix_web::test]
    async fn google_mobile_config_and_auth_enforce_configuration_and_nonempty_token() {
        let unconfigured = web::Data::new(dummy_state(None));
        let app_unconfigured = actix_test::init_service(
            App::new()
                .app_data(unconfigured)
                .route(
                    "/api/v1/auth/google/mobile/config",
                    web::get().to(google_mobile_config),
                )
                .route(
                    "/api/v1/auth/google/mobile",
                    web::post().to(google_mobile_auth),
                ),
        )
        .await;

        let cfg_req = actix_test::TestRequest::get()
            .uri("/api/v1/auth/google/mobile/config")
            .to_request();
        let cfg_resp = actix_test::call_service(&app_unconfigured, cfg_req).await;
        assert_eq!(cfg_resp.status(), 409);

        let auth_req = actix_test::TestRequest::post()
            .uri("/api/v1/auth/google/mobile")
            .set_json(serde_json::json!({ "id_token": "abc.def.ghi", "preferred_locale": "rw" }))
            .to_request();
        let auth_resp = actix_test::call_service(&app_unconfigured, auth_req).await;
        assert_eq!(auth_resp.status(), 409);

        let configured = web::Data::new(dummy_state(Some(TEST_CLIENT_ID)));
        let app_configured = actix_test::init_service(
            App::new()
                .app_data(configured)
                .route(
                    "/api/v1/auth/google/mobile/config",
                    web::get().to(google_mobile_config),
                )
                .route(
                    "/api/v1/auth/google/mobile",
                    web::post().to(google_mobile_auth),
                ),
        )
        .await;

        let ok_cfg_req = actix_test::TestRequest::get()
            .uri("/api/v1/auth/google/mobile/config")
            .to_request();
        let ok_cfg: GoogleMobileConfigResponse =
            actix_test::call_and_read_body_json(&app_configured, ok_cfg_req).await;
        assert_eq!(ok_cfg.web_client_id, TEST_CLIENT_ID);

        let empty_tok_req = actix_test::TestRequest::post()
            .uri("/api/v1/auth/google/mobile")
            .set_json(serde_json::json!({ "id_token": "   ", "preferred_locale": "en" }))
            .to_request();
        let empty_tok_resp = actix_test::call_service(&app_configured, empty_tok_req).await;
        assert_eq!(empty_tok_resp.status(), 401);
    }

    #[actix_web::test]
    async fn google_mobile_link_requires_auth_and_validates_config_and_token() {
        let state = web::Data::new(dummy_state(Some(TEST_CLIENT_ID)));
        let app = actix_test::init_service(App::new().app_data(state).route(
            "/api/v1/auth/google/mobile/link",
            web::post().to(google_mobile_link),
        ))
        .await;

        let unauth_req = actix_test::TestRequest::post()
            .uri("/api/v1/auth/google/mobile/link")
            .set_json(serde_json::json!({ "id_token": "abc.def.ghi", "preferred_locale": "en" }))
            .to_request();
        let unauth_resp = actix_test::call_service(&app, unauth_req).await;
        assert_eq!(unauth_resp.status(), 401);

        let jwt = create_jwt(Uuid::new_v4(), Locale::En, "test_secret", 1).expect("test jwt");
        let empty_req = actix_test::TestRequest::post()
            .uri("/api/v1/auth/google/mobile/link")
            .insert_header(("Authorization", format!("Bearer {jwt}")))
            .set_json(serde_json::json!({ "id_token": "   ", "preferred_locale": "en" }))
            .to_request();
        let empty_resp = actix_test::call_service(&app, empty_req).await;
        assert_eq!(empty_resp.status(), 401);

        let unconfigured_state = web::Data::new(dummy_state(None));
        let app_unconfigured =
            actix_test::init_service(App::new().app_data(unconfigured_state).route(
                "/api/v1/auth/google/mobile/link",
                web::post().to(google_mobile_link),
            ))
            .await;
        let unconfigured_req = actix_test::TestRequest::post()
            .uri("/api/v1/auth/google/mobile/link")
            .insert_header(("Authorization", format!("Bearer {jwt}")))
            .set_json(serde_json::json!({ "id_token": "abc.def.ghi", "preferred_locale": "rw" }))
            .to_request();
        let unconfigured_resp = actix_test::call_service(&app_unconfigured, unconfigured_req).await;
        assert_eq!(unconfigured_resp.status(), 409);
    }
}
