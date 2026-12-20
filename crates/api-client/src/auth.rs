use serde::{Deserialize, Serialize};
use umuryango_core_domain::models::User;
use umuryango_i18n::Locale;

use crate::client::{ApiClient, ApiClientError, AuthResponse};
use crate::endpoints::ApiEndpoints;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AuthSession {
    pub token: Option<String>,
    pub user_id: Option<uuid::Uuid>,
}

impl AuthSession {
    pub fn new(token: String, user_id: uuid::Uuid) -> Self {
        Self {
            token: Some(token),
            user_id: Some(user_id),
        }
    }

    pub fn is_authenticated(&self) -> bool {
        self.token.is_some()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckPhoneRequest {
    pub phone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CheckPhoneResponse {
    pub exists: bool,
    pub normalized_phone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoogleStartRequest {
    pub preferred_locale: Option<Locale>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GoogleStartResponse {
    pub auth_url: String,
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoogleMobileAuthRequest {
    pub id_token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_locale: Option<Locale>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GoogleMobileConfigResponse {
    pub web_client_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GoogleProfilePrefill {
    pub full_name: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    pub google_signup_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
    pub linked_user: Option<User>,
    #[serde(default)]
    pub error: Option<String>,
}

impl ApiClient {
    pub async fn get_me(&self) -> Result<User, ApiClientError> {
        let url = format!("{}{}", self.base_url, ApiEndpoints::ME);
        let resp = self
            .http
            .get(&url)
            .headers(self.build_headers(None).await)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    pub async fn check_phone(&self, phone: &str) -> Result<CheckPhoneResponse, ApiClientError> {
        let url = format!("{}{}", self.base_url, ApiEndpoints::CHECK_PHONE);
        let req = CheckPhoneRequest {
            phone: phone.to_string(),
        };
        let resp = self
            .http
            .post(&url)
            .headers(self.build_headers(None).await)
            .json(&req)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    pub async fn start_google_auth(
        &self,
        preferred_locale: Option<Locale>,
    ) -> Result<GoogleStartResponse, ApiClientError> {
        let url = format!("{}{}", self.base_url, ApiEndpoints::GOOGLE_START);
        let req = GoogleStartRequest { preferred_locale };
        let resp = self
            .http
            .post(&url)
            .headers(self.build_headers(None).await)
            .json(&req)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    pub async fn start_google_link(
        &self,
        preferred_locale: Option<Locale>,
    ) -> Result<GoogleStartResponse, ApiClientError> {
        let url = format!("{}{}", self.base_url, ApiEndpoints::GOOGLE_LINK_START);
        let req = GoogleStartRequest { preferred_locale };
        let resp = self
            .http
            .post(&url)
            .headers(self.build_headers(None).await)
            .json(&req)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    pub async fn poll_google_auth(
        &self,
        state: &str,
    ) -> Result<GooglePollResponse, ApiClientError> {
        let url = format!(
            "{}{}?state={}",
            self.base_url,
            ApiEndpoints::GOOGLE_POLL,
            state
        );
        let resp = self
            .http
            .get(&url)
            .headers(self.build_headers(None).await)
            .send()
            .await?;
        let parsed = Self::handle_response::<GooglePollResponse>(resp).await?;
        if let Some(ref auth) = parsed.auth {
            self.set_token(Some(auth.token.clone())).await;
        }
        Ok(parsed)
    }

    pub async fn get_google_mobile_config(
        &self,
    ) -> Result<GoogleMobileConfigResponse, ApiClientError> {
        let url = format!("{}{}", self.base_url, ApiEndpoints::GOOGLE_MOBILE_CONFIG);
        let resp = self
            .http
            .get(&url)
            .headers(self.build_headers(None).await)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    pub async fn google_mobile_auth(
        &self,
        id_token: &str,
        preferred_locale: Option<Locale>,
    ) -> Result<AuthResponse, ApiClientError> {
        let url = format!("{}{}", self.base_url, ApiEndpoints::GOOGLE_MOBILE);
        let req = GoogleMobileAuthRequest {
            id_token: id_token.to_string(),
            preferred_locale,
        };
        let resp = self
            .http
            .post(&url)
            .headers(self.build_headers(None).await)
            .json(&req)
            .send()
            .await?;
        let parsed = Self::handle_response::<AuthResponse>(resp).await?;
        self.set_token(Some(parsed.token.clone())).await;
        Ok(parsed)
    }

    pub async fn google_mobile_link(
        &self,
        id_token: &str,
        preferred_locale: Option<Locale>,
    ) -> Result<User, ApiClientError> {
        let url = format!("{}{}", self.base_url, ApiEndpoints::GOOGLE_MOBILE_LINK);
        let req = GoogleMobileAuthRequest {
            id_token: id_token.to_string(),
            preferred_locale,
        };
        let resp = self
            .http
            .post(&url)
            .headers(self.build_headers(None).await)
            .json(&req)
            .send()
            .await?;
        Self::handle_response(resp).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_check_phone_and_google_dtos() {
        let check_req = serde_json::to_value(&CheckPhoneRequest {
            phone: "+250788123456".to_string(),
        })
        .expect("serialize check_phone");
        assert_eq!(check_req["phone"], "+250788123456");

        let check_resp: CheckPhoneResponse =
            serde_json::from_str(r#"{"exists":true,"normalized_phone":"+250788123456"}"#)
                .expect("deserialize check_phone response");
        assert!(check_resp.exists);
        assert_eq!(check_resp.normalized_phone, "+250788123456");

        let start_resp: GoogleStartResponse =
            serde_json::from_str(r#"{"auth_url":"https://accounts.google.com","state":"abc"}"#)
                .expect("deserialize google_start");
        assert_eq!(start_resp.state, "abc");

        let mobile_req = serde_json::to_value(&GoogleMobileAuthRequest {
            id_token: "eyJhbGciOiJSUzI1NiJ9.payload.sig".to_string(),
            preferred_locale: Some(Locale::Rw),
        })
        .expect("serialize google mobile auth request");
        assert_eq!(mobile_req["id_token"], "eyJhbGciOiJSUzI1NiJ9.payload.sig");
        assert_eq!(mobile_req["preferred_locale"], "rw");

        let mobile_cfg: GoogleMobileConfigResponse = serde_json::from_str(
            r#"{"web_client_id":"399841432122-abc.apps.googleusercontent.com"}"#,
        )
        .expect("deserialize google mobile config");
        assert_eq!(
            mobile_cfg.web_client_id,
            "399841432122-abc.apps.googleusercontent.com"
        );

        let poll_resp: GooglePollResponse =
            serde_json::from_str(r#"{"status":"pending"}"#).expect("deserialize google_poll");
        assert_eq!(poll_resp.status, "pending");
        assert!(poll_resp.auth.is_none());
        assert!(!poll_resp.is_new_account);
        assert!(!poll_resp.needs_registration);
        assert!(poll_resp.google_profile.is_none());
        assert!(poll_resp.linked_user.is_none());

        let reg_poll_resp: GooglePollResponse = serde_json::from_str(
            r#"{"status":"needs_registration","needs_registration":true,"google_profile":{"full_name":"Bruno","email":"bruno@gmail.com","avatar_url":"https://lh3.googleusercontent.com/a/bruno","google_signup_token":"tok"}}"#,
        )
        .expect("deserialize needs_registration google_poll");
        assert_eq!(reg_poll_resp.status, "needs_registration");
        assert!(reg_poll_resp.needs_registration);
        let profile = reg_poll_resp
            .google_profile
            .as_ref()
            .expect("google profile");
        assert_eq!(profile.full_name, "Bruno");
        assert_eq!(
            profile.avatar_url.as_deref(),
            Some("https://lh3.googleusercontent.com/a/bruno")
        );
    }
}
