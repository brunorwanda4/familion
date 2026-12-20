use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct UpdateProfileRequest {
    #[serde(default)]
    #[schema(example = "Bruno Hapiman")]
    pub full_name: Option<String>,
    #[serde(default)]
    #[schema(example = "2000-05-15")]
    pub birth_date: Option<NaiveDate>,
    #[serde(default)]
    #[schema(example = "+250788123456")]
    pub phone: Option<String>,
    #[serde(default)]
    #[schema(example = "MALE")]
    pub gender: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub regenerate_avatar: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct UpdateFamilyRequest {
    #[schema(example = "Umuryango w'Abahire")]
    pub name: String,
    #[serde(default)]
    #[schema(example = "Rwanda & Diaspora joint custody ledger")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct RegisterDeviceRequest {
    #[schema(example = "a3f7d22a-8b9f-4e1a-b2d1-98a4a6e3f011")]
    pub device_fingerprint: String,
    #[schema(example = "Bruno Windows Desktop")]
    pub device_name: String,
    #[schema(example = "windows")]
    pub platform: String,
    #[schema(example = "0.1.0")]
    pub app_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct RegisterPushTokenRequest {
    #[schema(example = "android")]
    pub platform: String,
    #[schema(example = "fcm_device_token_example")]
    pub token: String,
    #[serde(default)]
    #[schema(example = "rw")]
    pub locale: Option<String>,
    #[serde(default = "default_true")]
    pub hide_balances_on_lock_screen: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct DeletePushTokenRequest {
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct PushTokenStatusResponse {
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct UserDeviceView {
    pub id: Uuid,
    pub device_fingerprint: String,
    pub device_name: String,
    pub platform: String,
    pub app_version: String,
    pub last_seen_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub is_current: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreferenceMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CornerRadiusPreset {
    Sharp,
    Subtle,
    #[default]
    Default,
    Rounded,
    Pill,
}

impl CornerRadiusPreset {
    pub const fn all() -> [Self; 5] {
        [
            Self::Sharp,
            Self::Subtle,
            Self::Default,
            Self::Rounded,
            Self::Pill,
        ]
    }

    pub const fn base_px(self) -> f32 {
        match self {
            Self::Sharp => 0.0,
            Self::Subtle => 6.0,
            Self::Default => 10.0,
            Self::Rounded => 14.0,
            Self::Pill => 18.0,
        }
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Sharp => "sharp",
            Self::Subtle => "subtle",
            Self::Default => "default",
            Self::Rounded => "rounded",
            Self::Pill => "pill",
        }
    }

    pub fn from_slug(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "sharp" | "none" | "0" => Self::Sharp,
            "subtle" | "sm" | "6" => Self::Subtle,
            "rounded" | "xl" | "14" => Self::Rounded,
            "pill" | "2xl" | "18" => Self::Pill,
            _ => Self::Default,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationPreferences {
    #[serde(default = "default_true")]
    pub phone_notifications_enabled: bool,
    #[serde(default = "default_true")]
    pub transaction_alerts: bool,
    #[serde(default = "default_true")]
    pub loan_and_handover_reminders: bool,
    #[serde(default = "default_true")]
    pub reminders_enabled: bool,
    #[serde(default = "default_true")]
    pub hide_balances_on_lock_screen: bool,
    #[serde(default = "default_true")]
    pub update_alerts: bool,
    #[serde(default = "default_true")]
    pub sound_enabled: bool,
}

impl Default for NotificationPreferences {
    fn default() -> Self {
        Self {
            phone_notifications_enabled: true,
            transaction_alerts: true,
            loan_and_handover_reminders: true,
            reminders_enabled: true,
            hide_balances_on_lock_screen: true,
            update_alerts: true,
            sound_enabled: true,
        }
    }
}
