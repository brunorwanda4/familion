use umuryango_core_domain::models::{
    DeletePushTokenRequest, Family, PushTokenStatusResponse, RegisterDeviceRequest,
    RegisterPushTokenRequest, UpdateFamilyRequest, UpdateProfileRequest, User, UserDeviceView,
};
use uuid::Uuid;

use crate::client::{ApiClient, ApiClientError};
use crate::endpoints::ApiEndpoints;

impl ApiClient {
    pub async fn update_profile(&self, req: &UpdateProfileRequest) -> Result<User, ApiClientError> {
        let url = format!("{}{}", self.base_url, ApiEndpoints::PROFILE);
        let resp = self
            .http
            .patch(&url)
            .headers(self.build_headers(None).await)
            .json(req)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    pub async fn update_family(
        &self,
        family_id: Uuid,
        req: &UpdateFamilyRequest,
    ) -> Result<Family, ApiClientError> {
        let url = format!("{}{}/{}", self.base_url, ApiEndpoints::FAMILIES, family_id);
        let resp = self
            .http
            .patch(&url)
            .headers(self.build_headers(None).await)
            .json(req)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    pub async fn remove_family_member(
        &self,
        family_id: Uuid,
        member_id: Uuid,
    ) -> Result<(), ApiClientError> {
        let url = format!(
            "{}{}/{}/members/{}",
            self.base_url,
            ApiEndpoints::FAMILIES,
            family_id,
            member_id
        );
        let resp = self
            .http
            .delete(&url)
            .headers(self.build_headers(None).await)
            .send()
            .await?;
        let _: serde_json::Value = Self::handle_response(resp).await?;
        Ok(())
    }

    pub async fn list_devices(
        &self,
        current_fingerprint: Option<&str>,
    ) -> Result<Vec<UserDeviceView>, ApiClientError> {
        let url = match current_fingerprint.map(str::trim).filter(|s| !s.is_empty()) {
            Some(fp) => format!(
                "{}{}?current_fingerprint={}",
                self.base_url,
                ApiEndpoints::DEVICES,
                fp
            ),
            None => format!("{}{}", self.base_url, ApiEndpoints::DEVICES),
        };
        let resp = self
            .http
            .get(&url)
            .headers(self.build_headers(None).await)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    pub async fn register_device(
        &self,
        req: &RegisterDeviceRequest,
    ) -> Result<UserDeviceView, ApiClientError> {
        let url = format!("{}{}", self.base_url, ApiEndpoints::DEVICES);
        let resp = self
            .http
            .post(&url)
            .headers(self.build_headers(None).await)
            .json(req)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    pub async fn revoke_device(&self, device_id: Uuid) -> Result<(), ApiClientError> {
        let url = format!("{}{}/{}", self.base_url, ApiEndpoints::DEVICES, device_id);
        let resp = self
            .http
            .delete(&url)
            .headers(self.build_headers(None).await)
            .send()
            .await?;
        let _: serde_json::Value = Self::handle_response(resp).await?;
        Ok(())
    }

    pub async fn register_push_token(
        &self,
        req: &RegisterPushTokenRequest,
    ) -> Result<PushTokenStatusResponse, ApiClientError> {
        let url = format!("{}{}", self.base_url, ApiEndpoints::DEVICE_PUSH_TOKEN);
        let resp = self
            .http
            .post(&url)
            .headers(self.build_headers(None).await)
            .json(req)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    pub async fn delete_push_token(&self, token: Option<&str>) -> Result<(), ApiClientError> {
        let url = format!("{}{}", self.base_url, ApiEndpoints::DEVICE_PUSH_TOKEN);
        let mut req = self
            .http
            .delete(&url)
            .headers(self.build_headers(None).await);
        if let Some(clean_token) = token.map(str::trim).filter(|t| !t.is_empty()) {
            req = req.json(&DeletePushTokenRequest {
                token: clean_token.to_string(),
            });
        }
        let resp = req.send().await?;
        let _: PushTokenStatusResponse = Self::handle_response(resp).await?;
        Ok(())
    }
}
