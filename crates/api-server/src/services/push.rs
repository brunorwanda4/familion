use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tokio::sync::RwLock;
use tracing::{debug, warn};
use umuryango_i18n::{Locale, t, t_args};
use uuid::Uuid;

#[derive(Debug, Clone, Deserialize)]
struct ServiceAccountJson {
    project_id: String,
    client_email: String,
    private_key: String,
    #[serde(default = "default_token_uri")]
    token_uri: String,
}

fn default_token_uri() -> String {
    "https://oauth2.googleapis.com/token".to_string()
}

#[derive(Debug, Serialize)]
struct GoogleJwtClaims<'a> {
    iss: &'a str,
    sub: &'a str,
    scope: &'a str,
    aud: &'a str,
    iat: i64,
    exp: i64,
}

#[derive(Debug, Deserialize)]
struct OAuthTokenResponse {
    access_token: String,
    #[serde(default = "default_expires_in")]
    expires_in: i64,
}

fn default_expires_in() -> i64 {
    3600
}

#[derive(Debug, Clone)]
struct CachedFcmAccessToken {
    access_token: String,
    expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub enum PushTrigger {
    JoinRequestSubmitted {
        family_name: String,
        requester_name: String,
        request_id: Option<Uuid>,
    },
    JoinRequestApproved {
        family_name: String,
        actor_name: String,
        family_id: Uuid,
    },
    JoinRequestDeclined {
        family_name: String,
        actor_name: String,
        family_id: Uuid,
    },
    CustodyHandover {
        tx_id: Uuid,
        actor_name: String,
        from_wallet: String,
        to_wallet: String,
        amount_formatted: String,
    },
    FamilyIncomeAdded {
        tx_id: Uuid,
        actor_name: String,
        wallet_name: String,
        source_desc: String,
        amount_formatted: String,
    },
    FamilyExpenseLogged {
        tx_id: Uuid,
        actor_name: String,
        wallet_name: String,
        category: String,
        amount_formatted: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FcmDataPayload {
    pub channel: &'static str,
    pub target_screen: &'static str,
    pub item_id: String,
    pub title: String,
    pub body: String,
    pub priority: &'static str,
    pub event_type: &'static str,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct PushTokenRow {
    token: String,
    locale: String,
    hide_balances_on_lock_screen: bool,
}

#[derive(Clone)]
pub struct PushService {
    service_account: Option<ServiceAccountJson>,
    token_cache: Arc<RwLock<Option<CachedFcmAccessToken>>>,
}

impl PushService {
    pub fn from_env() -> Self {
        let Ok(raw) = std::env::var("FIREBASE_SERVICE_ACCOUNT_JSON") else {
            return Self::disabled();
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Self::disabled();
        }
        let json_payload = if trimmed.starts_with('{') {
            trimmed.to_string()
        } else {
            match std::fs::read_to_string(trimmed) {
                Ok(contents) => contents,
                Err(err) => {
                    warn!("Unable to read FIREBASE_SERVICE_ACCOUNT_JSON file path: {err}");
                    return Self::disabled();
                }
            }
        };

        match serde_json::from_str::<ServiceAccountJson>(&json_payload) {
            Ok(sa) => Self {
                service_account: Some(sa),
                token_cache: Arc::new(RwLock::new(None)),
            },
            Err(err) => {
                warn!("Invalid FIREBASE_SERVICE_ACCOUNT_JSON configuration: {err}");
                Self::disabled()
            }
        }
    }

    pub fn disabled() -> Self {
        Self {
            service_account: None,
            token_cache: Arc::new(RwLock::new(None)),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.service_account.is_some()
    }

    pub async fn dispatch_to_users(
        &self,
        db: &PgPool,
        http: &reqwest::Client,
        recipient_user_ids: &[Uuid],
        trigger: &PushTrigger,
    ) {
        if recipient_user_ids.is_empty() || !self.is_enabled() {
            return;
        }

        let rows = match sqlx::query_as::<_, PushTokenRow>(
            r#"
            SELECT token, locale, hide_balances_on_lock_screen
            FROM device_push_tokens
            WHERE user_id = ANY($1) AND platform = 'android'
            "#,
        )
        .bind(recipient_user_ids)
        .fetch_all(db)
        .await
        {
            Ok(rows) => rows,
            Err(err) => {
                warn!("Failed to query device push tokens: {err}");
                return;
            }
        };

        if rows.is_empty() {
            return;
        }

        let Some(access_token) = self.access_token(http).await else {
            return;
        };
        let Some(ref sa) = self.service_account else {
            return;
        };

        let endpoint = format!(
            "https://fcm.googleapis.com/v1/projects/{}/messages:send",
            sa.project_id
        );

        for row in rows {
            let locale = Locale::from_accept_language(&row.locale);
            let payload = format_push_payload(trigger, locale, row.hide_balances_on_lock_screen);
            let mut data_map = BTreeMap::new();
            data_map.insert("channel", payload.channel.to_string());
            data_map.insert("title", payload.title);
            data_map.insert("body", payload.body);
            data_map.insert("target_screen", payload.target_screen.to_string());
            data_map.insert("item_id", payload.item_id);
            data_map.insert("event_type", payload.event_type.to_string());

            let body = serde_json::json!({
                "message": {
                    "token": row.token,
                    "data": data_map,
                    "android": {
                        "priority": payload.priority
                    }
                }
            });

            match http
                .post(&endpoint)
                .bearer_auth(&access_token)
                .json(&body)
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => {
                    debug!("Dispatched FCM push ({}) to Android token", payload.channel);
                }
                Ok(resp) => {
                    let status = resp.status();
                    let text = resp.text().await.unwrap_or_default();
                    let should_prune = status.as_u16() == 404
                        || text.contains("UNREGISTERED")
                        || text.contains("registration-token-not-registered")
                        || text.contains("INVALID_ARGUMENT");
                    if should_prune {
                        let _ = sqlx::query("DELETE FROM device_push_tokens WHERE token = $1")
                            .bind(&row.token)
                            .execute(db)
                            .await;
                    }
                    warn!("FCM push failed ({status}): {text}");
                }
                Err(err) => {
                    warn!("FCM HTTP request failed: {err}");
                }
            }
        }
    }

    async fn access_token(&self, http: &reqwest::Client) -> Option<String> {
        let sa = self.service_account.as_ref()?;
        {
            let guard = self.token_cache.read().await;
            if let Some(ref cached) = *guard
                && cached.expires_at > Utc::now() + Duration::seconds(90)
            {
                return Some(cached.access_token.clone());
            }
        }

        let now = Utc::now();
        let claims = GoogleJwtClaims {
            iss: &sa.client_email,
            sub: &sa.client_email,
            scope: "https://www.googleapis.com/auth/firebase.messaging",
            aud: &sa.token_uri,
            iat: now.timestamp(),
            exp: (now + Duration::hours(1)).timestamp(),
        };

        let key = match EncodingKey::from_rsa_pem(sa.private_key.as_bytes()) {
            Ok(key) => key,
            Err(err) => {
                warn!("Invalid Firebase service account RSA private key: {err}");
                return None;
            }
        };

        let assertion = match encode(&Header::new(Algorithm::RS256), &claims, &key) {
            Ok(jwt) => jwt,
            Err(err) => {
                warn!("Failed to sign Firebase JWT assertion: {err}");
                return None;
            }
        };

        let resp = match http
            .post(&sa.token_uri)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
                ("assertion", assertion.as_str()),
            ])
            .send()
            .await
        {
            Ok(resp) => resp,
            Err(err) => {
                warn!("Failed to exchange Firebase OAuth2 token: {err}");
                return None;
            }
        };

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            warn!("Firebase OAuth2 token exchange failed ({status}): {text}");
            return None;
        }

        let parsed = match resp.json::<OAuthTokenResponse>().await {
            Ok(parsed) => parsed,
            Err(err) => {
                warn!("Failed to decode Firebase OAuth2 token response: {err}");
                return None;
            }
        };

        let cached = CachedFcmAccessToken {
            access_token: parsed.access_token.clone(),
            expires_at: Utc::now() + Duration::seconds(parsed.expires_in.max(120)),
        };
        let mut guard = self.token_cache.write().await;
        *guard = Some(cached);
        Some(parsed.access_token)
    }
}

pub fn format_push_payload(
    trigger: &PushTrigger,
    locale: Locale,
    hide_balances_on_lock_screen: bool,
) -> FcmDataPayload {
    match trigger {
        PushTrigger::JoinRequestSubmitted {
            family_name,
            requester_name,
            request_id,
        } => FcmDataPayload {
            channel: "family_approvals",
            target_screen: "notifications",
            item_id: request_id.map(|id| id.to_string()).unwrap_or_default(),
            title: t(locale, "notifications.push_title_family_approvals"),
            body: t_args(
                locale,
                "notifications.family_join_requested",
                &[("name", requester_name), ("family", family_name)],
            ),
            priority: "HIGH",
            event_type: "family_join_requested",
        },
        PushTrigger::JoinRequestApproved {
            family_name,
            actor_name,
            family_id,
        } => FcmDataPayload {
            channel: "family_approvals",
            target_screen: "notifications",
            item_id: family_id.to_string(),
            title: t(locale, "notifications.push_title_family_approvals"),
            body: t_args(
                locale,
                "notifications.family_join_approved",
                &[("actor", actor_name), ("family", family_name)],
            ),
            priority: "HIGH",
            event_type: "family_join_approved",
        },
        PushTrigger::JoinRequestDeclined {
            family_name,
            actor_name,
            family_id,
        } => FcmDataPayload {
            channel: "family_approvals",
            target_screen: "notifications",
            item_id: family_id.to_string(),
            title: t(locale, "notifications.push_title_family_approvals"),
            body: t_args(
                locale,
                "notifications.family_join_declined",
                &[("actor", actor_name), ("family", family_name)],
            ),
            priority: "HIGH",
            event_type: "family_join_declined",
        },
        PushTrigger::CustodyHandover {
            tx_id,
            actor_name,
            from_wallet,
            to_wallet,
            amount_formatted,
        } => {
            let body = if hide_balances_on_lock_screen {
                t_args(
                    locale,
                    "notifications.push_handover_hidden",
                    &[
                        ("actor", actor_name),
                        ("from_wallet", from_wallet),
                        ("to_wallet", to_wallet),
                    ],
                )
            } else {
                t_args(
                    locale,
                    "notifications.handover_completed",
                    &[
                        ("actor", actor_name),
                        ("amount", amount_formatted),
                        ("from_wallet", from_wallet),
                        ("to_wallet", to_wallet),
                    ],
                )
            };
            FcmDataPayload {
                channel: "family_approvals",
                target_screen: "money",
                item_id: tx_id.to_string(),
                title: t(locale, "notifications.push_title_money_activity"),
                body,
                priority: "HIGH",
                event_type: "custody_handover",
            }
        }
        PushTrigger::FamilyIncomeAdded {
            tx_id,
            actor_name,
            wallet_name,
            source_desc,
            amount_formatted,
        } => {
            let body = if hide_balances_on_lock_screen {
                t_args(
                    locale,
                    "notifications.push_income_hidden",
                    &[("actor", actor_name), ("wallet", wallet_name)],
                )
            } else {
                t_args(
                    locale,
                    "notifications.income_added",
                    &[
                        ("actor", actor_name),
                        ("amount", amount_formatted),
                        ("wallet", wallet_name),
                        ("source", source_desc),
                    ],
                )
            };
            FcmDataPayload {
                channel: "money_activity",
                target_screen: "money",
                item_id: tx_id.to_string(),
                title: t(locale, "notifications.push_title_money_activity"),
                body,
                priority: "NORMAL",
                event_type: "income_added",
            }
        }
        PushTrigger::FamilyExpenseLogged {
            tx_id,
            actor_name,
            wallet_name,
            category,
            amount_formatted,
        } => {
            let body = if hide_balances_on_lock_screen {
                t_args(
                    locale,
                    "notifications.push_expense_hidden",
                    &[
                        ("actor", actor_name),
                        ("wallet", wallet_name),
                        ("category", category),
                    ],
                )
            } else {
                t_args(
                    locale,
                    "notifications.expense_logged",
                    &[
                        ("actor", actor_name),
                        ("amount", amount_formatted),
                        ("wallet", wallet_name),
                        ("category", category),
                    ],
                )
            };
            FcmDataPayload {
                channel: "money_activity",
                target_screen: "money",
                item_id: tx_id.to_string(),
                title: t(locale, "notifications.push_title_money_activity"),
                body,
                priority: "NORMAL",
                event_type: "expense_logged",
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hide_balances_masks_amounts_in_lock_screen_push_payload() {
        let tx_id = Uuid::new_v4();
        let trigger = PushTrigger::FamilyExpenseLogged {
            tx_id,
            actor_name: "Jean".to_string(),
            wallet_name: "MoMo Family".to_string(),
            category: "Groceries".to_string(),
            amount_formatted: "45000".to_string(),
        };

        let hidden = format_push_payload(&trigger, Locale::En, true);
        assert_eq!(hidden.channel, "money_activity");
        assert_eq!(hidden.target_screen, "money");
        assert_eq!(hidden.item_id, tx_id.to_string());
        assert!(!hidden.body.contains("45000"));
        assert!(hidden.body.contains("Jean"));
        assert!(hidden.body.contains("MoMo Family"));

        let revealed_rw = format_push_payload(&trigger, Locale::Rw, false);
        assert!(revealed_rw.body.contains("45000"));
        assert!(revealed_rw.body.contains("Jean"));
    }

    #[test]
    fn join_request_uses_high_priority_family_approvals_channel() {
        let req_id = Uuid::new_v4();
        let trigger = PushTrigger::JoinRequestSubmitted {
            family_name: "Abahire".to_string(),
            requester_name: "Eric".to_string(),
            request_id: Some(req_id),
        };
        let payload = format_push_payload(&trigger, Locale::Rw, true);
        assert_eq!(payload.channel, "family_approvals");
        assert_eq!(payload.target_screen, "notifications");
        assert_eq!(payload.priority, "HIGH");
        assert!(payload.body.contains("Eric"));
        assert!(payload.body.contains("Abahire"));
    }
}
