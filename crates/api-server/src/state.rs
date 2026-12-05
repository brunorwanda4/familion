use chrono::{DateTime, Utc};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::sync::Arc;
use umuryango_core_domain::models::User;
use umuryango_i18n::Locale;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::handlers::auth::AuthResponse;
use crate::realtime::FamilyHub;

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
    pub google_oauth: Option<GoogleOAuthConfig>,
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
            google_oauth: GoogleOAuthConfig::from_env(),
            google_oauth_sessions: Arc::new(DashMap::new()),
            http_client: reqwest::Client::new(),
        }
    }

    pub fn with_google_oauth(mut self, config: Option<GoogleOAuthConfig>) -> Self {
        self.google_oauth = config;
        self
    }
}
