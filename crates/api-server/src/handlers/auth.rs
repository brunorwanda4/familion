use actix_web::{HttpResponse, web};
use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::str::FromStr;
use umuryango_core_domain::models::{
    FamilyRelationship, FamilyRole, FamilyWithRole, PendingFamilyInvite, User,
};
use umuryango_i18n::{Locale, Translator, terms};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::error::{ApiError, LocalizedErrorResponse};
use crate::handlers::auth_oauth::decode_google_signup_token;
use crate::middleware::{AuthenticatedUser, RequestLocale, create_jwt};
use crate::state::AppState;

fn is_false(value: &bool) -> bool {
    !*value
}

pub fn normalize_phone(raw: &str) -> String {
    let trimmed = raw.trim();
    let digits_only: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits_only.starts_with("250") && digits_only.len() == 12 {
        format!("+{}", digits_only)
    } else if digits_only.starts_with("25007") && digits_only.len() == 13 {
        format!("+250{}", &digits_only[4..])
    } else if digits_only.starts_with("07") && digits_only.len() == 10 {
        format!("+250{}", &digits_only[1..])
    } else if digits_only.starts_with('7') && digits_only.len() == 9 {
        format!("+250{}", digits_only)
    } else if trimmed.starts_with('+') {
        trimmed.to_string()
    } else if !digits_only.is_empty() {
        format!("+{}", digits_only)
    } else {
        trimmed.to_string()
    }
}

pub(crate) fn normalize_user_gender(raw: Option<&str>) -> String {
    FamilyRelationship::normalize_gender(raw.unwrap_or("")).to_string()
}

pub(crate) fn is_valid_birth_date(dob: NaiveDate, today: NaiveDate) -> bool {
    let mut age = today.year() - dob.year();
    if (today.month(), today.day()) < (dob.month(), dob.day()) {
        age -= 1;
    }
    (13..=120).contains(&age)
}

pub(crate) fn resolve_registration_avatar(
    verified_google_avatar: Option<&str>,
    payload_avatar_url: Option<&str>,
    user_id: Uuid,
    gender: &str,
    birth_date: Option<NaiveDate>,
) -> Option<String> {
    let existing = verified_google_avatar
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            payload_avatar_url
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        });

    existing.or_else(|| {
        crate::avatar::generate_default_avatar_uri(&user_id.to_string(), gender, birth_date)
    })
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RegisterPayload {
    #[schema(example = "Bruno Hapiman")]
    pub full_name: String,
    #[schema(example = "+250788123456")]
    pub phone: Option<String>,
    #[schema(example = "+250788123456")]
    pub phone_number: Option<String>,
    #[schema(example = "MALE")]
    pub gender: Option<String>,
    #[schema(example = "1998-05-14")]
    pub birth_date: Option<NaiveDate>,
    #[schema(example = "Secret123!")]
    pub password: String,
    #[schema(example = "Secret123!")]
    pub confirm_password: Option<String>,
    #[schema(example = "bruno@example.rw")]
    pub email: Option<String>,
    #[schema(example = "https://lh3.googleusercontent.com/a/example")]
    pub avatar_url: Option<String>,
    pub google_signup_token: Option<String>,
    #[schema(example = "rw")]
    pub preferred_locale: Option<Locale>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginPayload {
    #[schema(example = "+250788123456")]
    pub phone: Option<String>,
    #[schema(example = "+250788123456")]
    pub login: Option<String>,
    #[schema(example = "Secret123!")]
    pub password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateLocalePayload {
    #[schema(example = "en")]
    pub locale: Locale,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuthResponse {
    #[schema(example = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9...")]
    pub token: String,
    pub user: User,
    #[serde(default)]
    pub families: Vec<FamilyWithRole>,
    #[serde(default)]
    pub pending_invites: Vec<PendingFamilyInvite>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_new_account: bool,
}

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct AuthUserRecord {
    pub id: Uuid,
    pub email: Option<String>,
    pub avatar_url: Option<String>,
    pub phone: String,
    pub gender: String,
    pub birth_date: Option<NaiveDate>,
    pub full_name: String,
    pub preferred_locale: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub(crate) async fn load_auth_response_for_user(
    db: &PgPool,
    jwt_secret: &str,
    user_row: AuthUserRecord,
    fallback_locale: Locale,
) -> Result<AuthResponse, ApiError> {
    let user_locale = Locale::from_str(&user_row.preferred_locale).unwrap_or(fallback_locale);
    let token = create_jwt(user_row.id, user_locale, jwt_secret, 72)
        .map_err(|e| ApiError::internal(format!("JWT creation error: {}", e), user_locale))?;

    #[derive(sqlx::FromRow)]
    struct FamilyRow {
        id: Uuid,
        name: String,
        description: Option<String>,
        currency: String,
        created_by: Uuid,
        role: String,
        relationship_role: Option<String>,
        invite_code: Option<String>,
        joined_at: DateTime<Utc>,
    }

    let family_rows = sqlx::query_as::<_, FamilyRow>(
        r#"
        SELECT f.id, f.name, f.description, f.currency, f.created_by, fm.role::TEXT as role, fm.relationship_role, f.invite_code, fm.joined_at
        FROM families f
        JOIN family_members fm ON f.id = fm.family_id
        WHERE fm.user_id = $1 AND fm.is_active = TRUE
        ORDER BY fm.joined_at ASC
        "#,
    )
    .bind(user_row.id)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    let families = family_rows
        .into_iter()
        .map(|r| {
            let role = match r.role.to_lowercase().as_str() {
                "head" => FamilyRole::Head,
                "custodian" | "treasurer" => FamilyRole::Custodian,
                _ => FamilyRole::Member,
            };
            FamilyWithRole {
                id: r.id,
                name: r.name,
                description: r.description,
                currency: r.currency,
                created_by: Some(r.created_by),
                role,
                relationship_role: r.relationship_role,
                invite_code: r.invite_code,
                joined_at: r.joined_at,
            }
        })
        .collect::<Vec<_>>();

    #[derive(sqlx::FromRow)]
    struct PendingInviteRow {
        id: Uuid,
        family_id: Uuid,
        family_name: String,
        invited_by_name: String,
        invited_phone: String,
        role: String,
        status: String,
        created_at: DateTime<Utc>,
    }

    let pending_invites = if user_row.phone.trim().is_empty() {
        Vec::new()
    } else {
        let clean_phone = normalize_phone(&user_row.phone);
        let pending_rows = sqlx::query_as::<_, PendingInviteRow>(
            r#"
            SELECT
                fpi.id,
                fpi.family_id,
                f.name as family_name,
                COALESCE(u.full_name, 'Family Head') as invited_by_name,
                fpi.invited_phone,
                fpi.role,
                fpi.status,
                fpi.created_at
            FROM family_phone_invites fpi
            JOIN families f ON fpi.family_id = f.id
            LEFT JOIN users u ON fpi.invited_by_user_id = u.id
            WHERE (fpi.invited_phone = $1 OR fpi.invited_phone = $2)
              AND fpi.status = 'PENDING'
            ORDER BY fpi.created_at DESC
            "#,
        )
        .bind(&user_row.phone)
        .bind(&clean_phone)
        .fetch_all(db)
        .await
        .unwrap_or_default();

        pending_rows
            .into_iter()
            .map(|r| {
                let role = match r.role.to_lowercase().as_str() {
                    "head" => FamilyRole::Head,
                    "custodian" | "treasurer" => FamilyRole::Custodian,
                    _ => FamilyRole::Member,
                };
                PendingFamilyInvite {
                    id: r.id,
                    family_id: r.family_id,
                    family_name: r.family_name,
                    invited_by_name: r.invited_by_name,
                    invited_phone: r.invited_phone,
                    role,
                    status: r.status,
                    created_at: r.created_at,
                }
            })
            .collect::<Vec<_>>()
    };

    let phone_number = if user_row.phone.trim().is_empty() {
        None
    } else {
        Some(user_row.phone.clone())
    };

    let user = User {
        id: user_row.id,
        email: user_row.email,
        avatar_url: user_row.avatar_url,
        phone: user_row.phone,
        phone_number,
        gender: normalize_user_gender(Some(&user_row.gender)),
        birth_date: user_row.birth_date,
        full_name: user_row.full_name,
        preferred_locale: user_locale,
        is_active: user_row.is_active,
        created_at: user_row.created_at,
        updated_at: user_row.updated_at,
    };

    Ok(AuthResponse {
        token,
        user,
        families,
        pending_invites,
        is_new_account: false,
    })
}

/// Register a new user and provision their default personal cash wallet
#[utoipa::path(
    post,
    path = "/api/v1/auth/register",
    tag = "Auth",
    request_body = RegisterPayload,
    params(
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 201, description = "User registered successfully", body = AuthResponse),
        (status = 409, description = "Validation or duplicate conflict", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn register(
    data: web::Data<AppState>,
    locale: RequestLocale,
    payload: web::Json<RegisterPayload>,
) -> Result<HttpResponse, ApiError> {
    let loc = payload.preferred_locale.unwrap_or(locale.0);

    let full_name = payload.full_name.trim();
    if full_name.is_empty() {
        let msg = if loc == Locale::Rw {
            "Ugomba gutanga amazina yawe yose."
        } else {
            "Full name is required."
        };
        return Err(ApiError::conflict(msg, loc));
    }

    if let Some(dob) = payload.birth_date
        && !is_valid_birth_date(dob, Utc::now().date_naive())
    {
        return Err(ApiError::conflict(
            umuryango_i18n::t(loc, "auth.dob_invalid"),
            loc,
        ));
    }

    let (google_id, verified_google_email, verified_google_avatar) = if let Some(tok) = payload
        .google_signup_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let claims = decode_google_signup_token(tok, &data.jwt_secret).map_err(|_| {
            ApiError::conflict(umuryango_i18n::t(loc, "auth.google_signup_expired"), loc)
        })?;
        (Some(claims.sub), claims.email, claims.avatar_url)
    } else {
        (None, None, None)
    };

    let effective_email = verified_google_email.or_else(|| {
        payload
            .email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    });

    let raw_phone = payload
        .phone
        .as_deref()
        .or(payload.phone_number.as_deref())
        .unwrap_or("")
        .trim();

    if raw_phone.is_empty() && effective_email.is_none() {
        let msg = if loc == Locale::Rw {
            "Ugomba gutanga nimero ya telefoni cyangwa imeri."
        } else {
            "You must provide a phone number or email."
        };
        return Err(ApiError::conflict(msg, loc));
    }

    let clean_phone = normalize_phone(raw_phone);

    // Validate password confirmation if provided
    if let Some(confirm) = &payload.confirm_password {
        if confirm != &payload.password {
            let msg = Translator::t(loc, terms::ERR_PASSWORD_MISMATCH, None);
            return Err(ApiError::conflict(msg, loc));
        }
    }

    if payload.password.len() < 6 {
        let msg = if loc == Locale::Rw {
            "Ijambobanga rigomba kugira byibuze inyuguti 6."
        } else {
            "Password must be at least 6 characters long."
        };
        return Err(ApiError::conflict(msg, loc));
    }

    // Check if account with phone number already exists
    if !clean_phone.is_empty() {
        let existing = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users WHERE phone = $1")
            .bind(&clean_phone)
            .fetch_one(&data.db)
            .await
            .map_err(|e| ApiError::database(e, loc))?;

        if existing > 0 {
            let msg = Translator::t(loc, terms::ERR_PHONE_ALREADY_EXISTS, None);
            return Err(ApiError::conflict(msg, loc));
        }
    }

    if let Some(ref gid) = google_id {
        let existing =
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users WHERE google_id = $1")
                .bind(gid)
                .fetch_one(&data.db)
                .await
                .map_err(|e| ApiError::database(e, loc))?;
        if existing > 0 {
            return Err(ApiError::conflict(
                umuryango_i18n::t(loc, "auth.email_already_exists"),
                loc,
            ));
        }
    }

    if let Some(ref email) = effective_email {
        let existing = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM users WHERE LOWER(email) = LOWER($1)",
        )
        .bind(email)
        .fetch_one(&data.db)
        .await
        .map_err(|e| ApiError::database(e, loc))?;
        if existing > 0 {
            return Err(ApiError::conflict(
                umuryango_i18n::t(loc, "auth.email_already_exists"),
                loc,
            ));
        }
    }

    // Hash password using Argon2id
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let password_hash = argon2
        .hash_password(payload.password.as_bytes(), &salt)
        .map_err(|e| ApiError::internal(format!("Password hashing error: {}", e), loc))?
        .to_string();

    let user_id = Uuid::new_v4();
    let now = Utc::now();
    let gender_val = normalize_user_gender(payload.gender.as_deref());
    let effective_avatar = resolve_registration_avatar(
        verified_google_avatar.as_deref(),
        payload.avatar_url.as_deref(),
        user_id,
        &gender_val,
        payload.birth_date,
    );

    let mut tx = data
        .db
        .begin()
        .await
        .map_err(|e| ApiError::database(e, loc))?;

    // Insert user
    sqlx::query(
        r#"
        INSERT INTO users (id, email, phone, google_id, avatar_url, full_name, gender, birth_date, password_hash, preferred_locale, is_active, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10::app_locale, TRUE, $11, $11)
        "#,
    )
    .bind(user_id)
    .bind(&effective_email)
    .bind(&clean_phone)
    .bind(&google_id)
    .bind(&effective_avatar)
    .bind(full_name)
    .bind(&gender_val)
    .bind(payload.birth_date)
    .bind(&password_hash)
    .bind(loc.as_str())
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    // Create default personal wallet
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

    // Check for any PENDING family invites matching user's phone
    #[derive(sqlx::FromRow)]
    struct PendingInviteRow {
        id: Uuid,
        family_id: Uuid,
        family_name: String,
        invited_by_name: String,
        invited_phone: String,
        role: String,
        status: String,
        created_at: DateTime<Utc>,
    }

    let pending_rows = sqlx::query_as::<_, PendingInviteRow>(
        r#"
        SELECT
            fpi.id,
            fpi.family_id,
            f.name as family_name,
            COALESCE(u.full_name, 'Family Head') as invited_by_name,
            fpi.invited_phone,
            fpi.role,
            fpi.status,
            fpi.created_at
        FROM family_phone_invites fpi
        JOIN families f ON fpi.family_id = f.id
        LEFT JOIN users u ON fpi.invited_by_user_id = u.id
        WHERE (fpi.invited_phone = $1 OR fpi.invited_phone = $2)
          AND fpi.status = 'PENDING'
        ORDER BY fpi.created_at DESC
        "#,
    )
    .bind(&clean_phone)
    .bind(raw_phone)
    .fetch_all(&data.db)
    .await
    .unwrap_or_default();

    let pending_invites = pending_rows
        .into_iter()
        .map(|r| {
            let role = match r.role.to_lowercase().as_str() {
                "head" => FamilyRole::Head,
                "custodian" | "treasurer" => FamilyRole::Custodian,
                _ => FamilyRole::Member,
            };
            PendingFamilyInvite {
                id: r.id,
                family_id: r.family_id,
                family_name: r.family_name,
                invited_by_name: r.invited_by_name,
                invited_phone: r.invited_phone,
                role,
                status: r.status,
                created_at: r.created_at,
            }
        })
        .collect::<Vec<_>>();

    let token = create_jwt(user_id, loc, &data.jwt_secret, 72)
        .map_err(|e| ApiError::internal(format!("JWT creation error: {}", e), loc))?;

    let user = User {
        id: user_id,
        email: effective_email,
        avatar_url: effective_avatar,
        phone: clean_phone.clone(),
        phone_number: Some(clean_phone),
        gender: gender_val,
        birth_date: payload.birth_date,
        full_name: full_name.to_string(),
        preferred_locale: loc,
        is_active: true,
        created_at: now,
        updated_at: now,
    };

    Ok(HttpResponse::Created().json(AuthResponse {
        token,
        user,
        families: Vec::new(),
        pending_invites,
        is_new_account: true,
    }))
}

/// Authenticate via phone and password, returning a JWT token with families and pending invites
#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    tag = "Auth",
    request_body = LoginPayload,
    params(
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "User authenticated successfully", body = AuthResponse),
        (status = 401, description = "Invalid credentials", body = LocalizedErrorResponse),
        (status = 403, description = "Account disabled", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn login(
    data: web::Data<AppState>,
    locale: RequestLocale,
    payload: web::Json<LoginPayload>,
) -> Result<HttpResponse, ApiError> {
    let loc = locale.0;

    let raw_login = payload
        .phone
        .as_deref()
        .or(payload.login.as_deref())
        .unwrap_or("")
        .trim();

    if raw_login.is_empty() || payload.password.is_empty() {
        let msg = umuryango_i18n::t(loc, "errors.phone_password_required");
        return Err(ApiError::unauthorized(msg, loc));
    }

    let clean_phone = normalize_phone(raw_login);

    #[derive(sqlx::FromRow)]
    struct LoginUserRow {
        id: Uuid,
        email: Option<String>,
        avatar_url: Option<String>,
        phone: String,
        gender: String,
        birth_date: Option<NaiveDate>,
        full_name: String,
        password_hash: Option<String>,
        preferred_locale: String,
        is_active: bool,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    }

    let row = sqlx::query_as::<_, LoginUserRow>(
        r#"
        SELECT id, email, avatar_url, COALESCE(phone, '') as phone, gender, birth_date, full_name, password_hash, preferred_locale::TEXT as preferred_locale, is_active, created_at, updated_at
        FROM users
        WHERE phone = $1 OR phone = $2 OR email = $2
        "#,
    )
    .bind(&clean_phone)
    .bind(raw_login)
    .fetch_optional(&data.db)
    .await
    .map_err(|e| ApiError::database(e, loc))?;

    let Some(user_row) = row else {
        let msg = Translator::t(loc, terms::ERR_INVALID_CREDENTIALS, None);
        return Err(ApiError::unauthorized(msg, loc));
    };

    if !user_row.is_active {
        let msg = if loc == Locale::Rw {
            "Konti yawe yahagaritswe."
        } else {
            "Your account is disabled."
        };
        return Err(ApiError::forbidden(msg, loc));
    }

    let Some(password_hash) = user_row.password_hash.as_deref() else {
        let msg = umuryango_i18n::t(loc, "auth.google_no_password_hint");
        return Err(ApiError::unauthorized(msg, loc));
    };

    // Verify Argon2 password hash
    let parsed_hash = PasswordHash::new(password_hash)
        .map_err(|e| ApiError::internal(format!("Invalid stored password hash: {}", e), loc))?;

    if Argon2::default()
        .verify_password(payload.password.as_bytes(), &parsed_hash)
        .is_err()
    {
        let msg = Translator::t(loc, terms::ERR_INVALID_CREDENTIALS, None);
        return Err(ApiError::unauthorized(msg, loc));
    }

    let auth = load_auth_response_for_user(
        &data.db,
        &data.jwt_secret,
        AuthUserRecord {
            id: user_row.id,
            email: user_row.email,
            avatar_url: user_row.avatar_url,
            phone: user_row.phone,
            gender: user_row.gender,
            birth_date: user_row.birth_date,
            full_name: user_row.full_name,
            preferred_locale: user_row.preferred_locale,
            is_active: user_row.is_active,
            created_at: user_row.created_at,
            updated_at: user_row.updated_at,
        },
        loc,
    )
    .await?;

    Ok(HttpResponse::Ok().json(auth))
}

/// Fetch the authenticated user's profile from PostgreSQL
#[utoipa::path(
    get,
    path = "/api/v1/auth/me",
    tag = "Auth",
    security(("bearer_auth" = [])),
    params(
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Authenticated user profile", body = User),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn get_me(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
) -> Result<HttpResponse, ApiError> {
    let row = sqlx::query_as::<_, AuthUserRecord>(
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
    .map_err(|e| ApiError::database(e, user.locale))?;

    let Some(user_row) = row else {
        let msg = Translator::t(user.locale, terms::ERR_INVALID_CREDENTIALS, None);
        return Err(ApiError::unauthorized(msg, user.locale));
    };

    if !user_row.is_active {
        let msg = if user.locale == Locale::Rw {
            "Konti yawe yahagaritswe."
        } else {
            "Your account is disabled."
        };
        return Err(ApiError::forbidden(msg, user.locale));
    }

    let user_locale = Locale::from_str(&user_row.preferred_locale).unwrap_or(user.locale);
    let phone_number = if user_row.phone.trim().is_empty() {
        None
    } else {
        Some(user_row.phone.clone())
    };

    let profile = User {
        id: user_row.id,
        full_name: user_row.full_name,
        email: user_row.email,
        avatar_url: user_row.avatar_url,
        phone: user_row.phone,
        phone_number,
        gender: normalize_user_gender(Some(&user_row.gender)),
        birth_date: user_row.birth_date,
        preferred_locale: user_locale,
        is_active: user_row.is_active,
        created_at: user_row.created_at,
        updated_at: user_row.updated_at,
    };

    Ok(HttpResponse::Ok().json(profile))
}

/// Update preferred language (rw / en) for the authenticated user
#[utoipa::path(
    put,
    path = "/api/v1/auth/locale",
    tag = "Auth",
    security(("bearer_auth" = [])),
    request_body = UpdateLocalePayload,
    params(
        ("Accept-Language" = Option<String>, Header, description = "Language preference (rw or en)")
    ),
    responses(
        (status = 200, description = "Locale updated successfully"),
        (status = 401, description = "Unauthorized", body = LocalizedErrorResponse),
        (status = 500, description = "Internal server error", body = LocalizedErrorResponse)
    )
)]
pub async fn update_locale(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    payload: web::Json<UpdateLocalePayload>,
) -> Result<HttpResponse, ApiError> {
    sqlx::query(
        r#"
        UPDATE users
        SET preferred_locale = $1::app_locale, updated_at = NOW()
        WHERE id = $2
        "#,
    )
    .bind(payload.locale.as_str())
    .bind(user.user_id)
    .execute(&data.db)
    .await
    .map_err(|e| ApiError::database(e, user.locale))?;

    let _ = sqlx::query(
        r#"
        UPDATE device_push_tokens
        SET locale = $1, updated_at = NOW()
        WHERE user_id = $2
        "#,
    )
    .bind(payload.locale.as_str())
    .bind(user.user_id)
    .execute(&data.db)
    .await;

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "status": "updated",
        "preferred_locale": payload.locale.as_str()
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_user_gender_handles_variants_and_whitespace() {
        assert_eq!(normalize_user_gender(Some(" male ")), "MALE");
        assert_eq!(normalize_user_gender(Some("m")), "MALE");
        assert_eq!(normalize_user_gender(Some("female")), "FEMALE");
        assert_eq!(normalize_user_gender(Some(" F ")), "FEMALE");
        assert_eq!(normalize_user_gender(Some("")), "OTHER");
        assert_eq!(normalize_user_gender(None), "OTHER");
    }

    #[test]
    fn birth_date_validator_enforces_age_bounds() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 1).expect("date");
        assert!(is_valid_birth_date(
            NaiveDate::from_ymd_opt(2000, 1, 15).expect("date"),
            today
        ));
        assert!(is_valid_birth_date(
            NaiveDate::from_ymd_opt(2013, 12, 1).expect("date"),
            today
        ));
        assert!(!is_valid_birth_date(
            NaiveDate::from_ymd_opt(2013, 12, 2).expect("date"),
            today
        ));
        assert!(!is_valid_birth_date(
            NaiveDate::from_ymd_opt(2027, 1, 1).expect("date"),
            today
        ));
        assert!(!is_valid_birth_date(
            NaiveDate::from_ymd_opt(1890, 1, 1).expect("date"),
            today
        ));
    }

    #[test]
    fn registration_avatar_preserves_google_avatar_and_generates_when_missing() {
        let user_id = Uuid::new_v4();
        let dob = NaiveDate::from_ymd_opt(2010, 5, 14);

        let google = resolve_registration_avatar(
            Some(" https://lh3.googleusercontent.com/a/bruno "),
            None,
            user_id,
            "MALE",
            dob,
        );
        assert_eq!(
            google.as_deref(),
            Some("https://lh3.googleusercontent.com/a/bruno")
        );

        let phone_generated = resolve_registration_avatar(None, None, user_id, "FEMALE", dob)
            .expect("phone signup should generate default avatar");
        assert!(phone_generated.starts_with("data:image/svg+xml;charset=utf-8,%3Csvg"));

        let google_without_pic =
            resolve_registration_avatar(Some("   "), Some(""), user_id, "MALE", dob)
                .expect("google signup without picture should generate default avatar");
        assert!(google_without_pic.starts_with("data:image/svg+xml;charset=utf-8,%3Csvg"));
    }
}
