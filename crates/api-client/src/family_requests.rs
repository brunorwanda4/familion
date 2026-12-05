use umuryango_core_domain::models::{FamilyJoinRequestView, UserNotificationView};
use uuid::Uuid;

use crate::client::{ApiClient, ApiClientError};
use crate::endpoints::ApiEndpoints;

impl ApiClient {
    pub async fn list_my_join_requests(
        &self,
    ) -> Result<Vec<FamilyJoinRequestView>, ApiClientError> {
        let url = format!("{}{}/join-requests", self.base_url, ApiEndpoints::FAMILIES);
        let resp = self
            .http
            .get(&url)
            .headers(self.build_headers(None).await)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    pub async fn list_family_join_requests(
        &self,
        family_id: Uuid,
    ) -> Result<Vec<FamilyJoinRequestView>, ApiClientError> {
        let url = format!(
            "{}{}/{}/join-requests",
            self.base_url,
            ApiEndpoints::FAMILIES,
            family_id
        );
        let resp = self
            .http
            .get(&url)
            .headers(self.build_headers(None).await)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    pub async fn accept_join_request(
        &self,
        family_id: Uuid,
        request_id: Uuid,
    ) -> Result<(), ApiClientError> {
        let url = format!(
            "{}{}/{}/join-requests/{}/accept",
            self.base_url,
            ApiEndpoints::FAMILIES,
            family_id,
            request_id
        );
        let resp = self
            .http
            .post(&url)
            .headers(self.build_headers(None).await)
            .send()
            .await?;
        let _: serde_json::Value = Self::handle_response(resp).await?;
        Ok(())
    }

    pub async fn decline_join_request(
        &self,
        family_id: Uuid,
        request_id: Uuid,
    ) -> Result<(), ApiClientError> {
        let url = format!(
            "{}{}/{}/join-requests/{}/decline",
            self.base_url,
            ApiEndpoints::FAMILIES,
            family_id,
            request_id
        );
        let resp = self
            .http
            .post(&url)
            .headers(self.build_headers(None).await)
            .send()
            .await?;
        let _: serde_json::Value = Self::handle_response(resp).await?;
        Ok(())
    }

    pub async fn list_notifications(&self) -> Result<Vec<UserNotificationView>, ApiClientError> {
        let url = format!("{}{}/notifications", self.base_url, ApiEndpoints::FAMILIES);
        let resp = self
            .http
            .get(&url)
            .headers(self.build_headers(None).await)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    pub async fn mark_all_notifications_read(&self) -> Result<(), ApiClientError> {
        let url = format!(
            "{}{}/notifications/read-all",
            self.base_url,
            ApiEndpoints::FAMILIES
        );
        let resp = self
            .http
            .post(&url)
            .headers(self.build_headers(None).await)
            .send()
            .await?;
        let _: serde_json::Value = Self::handle_response(resp).await?;
        Ok(())
    }
}
