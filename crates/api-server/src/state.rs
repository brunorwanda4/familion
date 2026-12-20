use chrono::{DateTime, Utc};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::sync::Arc;
use tokio::sync::RwLock;
use umuryango_core_domain::models::User;
use umuryango_i18n::Locale;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::handlers::auth::AuthResponse;
use crate::realtime::FamilyHub;
use crate::services::PushService;

#[derive(Debug, Clone)]
pub struct GoogleOAuthConfig {
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
}

impl GoogleOAuthConfig {
    pub fn from_env() -> Option<Self> {
        let client_id = std::env::var("GOOGLE_CLIENT_ID").ok()?.trim().to_string();
        let client_secret = std::env::var("GOOGLE_CLIENT_SECRET")
            .ok()?
            .trim()
            .to_string();
        if client_id.is_empty() || client_secret.is_empty() {
            return None;
        }
        let redirect_uri = std::env::var("GOOGLE_REDIRECT_URI")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "http://localhost:4433/api/v1/auth/google/callback".to_string());
        Some(Self {
            client_id,
            client_secret,
            redirect_uri,
        })
    }
}

pub fn resolve_google_web_client_id_from_env() -> Option<String> {
    std::env::var("GOOGLE_WEB_CLIENT_ID")
        .ok()
        .or_else(|| std::env::var("GOOGLE_CLIENT_ID").ok())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

#[derive(Debug, Clone)]
pub struct CachedGoogleJwks {
    pub keys: jsonwebtoken::jwk::JwkSet,
    pub fetched_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct GoogleProfilePrefill {
    #[schema(example = "Bruno Hapiman")]
    pub full_name: String,
    #[serde(default)]
    #[schema(example = "bruno@gmail.com")]
    pub email: Option<String>,
    #[serde(default)]
    #[schema(example = "https://lh3.googleusercontent.com/a/example")]
    pub avatar_url: Option<String>,
    pub google_signup_token: String,
}

#[derive(Debug, Clone)]
pub enum GoogleOAuthSessionStatus {
    Pending,
    Completed {
        auth: AuthResponse,
        is_new_account: bool,
    },
    NeedsRegistration(GoogleProfilePrefill),
    Linked(User),
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct GoogleOAuthSessionEntry {
    pub locale: Locale,
    pub created_at: DateTime<Utc>,
    pub link_user_id: Option<Uuid>,
    pub status: GoogleOAuthSessionStatus,
}

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub jwt_secret: String,
    pub public_web_url: String,
    pub family_hub: Arc<FamilyHub>,
    pub push_service: Arc<PushService>,
    pub google_oauth: Option<GoogleOAuthConfig>,
    pub google_web_client_id: Option<String>,
    pub google_jwks_cache: Arc<RwLock<Option<CachedGoogleJwks>>>,
    pub google_oauth_sessions: Arc<DashMap<String, GoogleOAuthSessionEntry>>,
    pub http_client: reqwest::Client,
}

impl AppState {
    pub fn new(db: PgPool, jwt_secret: String, public_web_url: String) -> Self {
        Self::with_hub(db, jwt_secret, public_web_url, Arc::new(FamilyHub::new()))
    }

    pub fn with_hub(
        db: PgPool,
        jwt_secret: String,
        public_web_url: String,
        family_hub: Arc<FamilyHub>,
    ) -> Self {
        Self {
            db,
            jwt_secret,
            public_web_url,
            family_hub,
            push_service: Arc::new(PushService::from_env()),
            google_oauth: GoogleOAuthConfig::from_env(),
            google_web_client_id: resolve_google_web_client_id_from_env(),
            google_jwks_cache: Arc::new(RwLock::new(None)),
            google_oauth_sessions: Arc::new(DashMap::new()),
            http_client: reqwest::Client::new(),
        }
    }

    pub fn with_google_oauth(mut self, config: Option<GoogleOAuthConfig>) -> Self {
        self.google_oauth = config;
        self
    }

    pub fn with_google_web_client_id(mut self, client_id: Option<String>) -> Self {
        self.google_web_client_id = client_id
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        self
    }

    pub fn effective_google_web_client_id(&self) -> Option<&str> {
        self.google_web_client_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.google_oauth
                    .as_ref()
                    .map(|cfg| cfg.client_id.trim())
                    .filter(|s| !s.is_empty())
            })
    }
}
