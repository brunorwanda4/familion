use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use umuryango_i18n::loader::{EN_JSON, RW_JSON};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

pub const ALLOWED_PLATFORMS: &[&str] = &["android", "windows", "ota", "linux", "macos"];

#[derive(Debug, Deserialize, IntoParams, ToSchema)]
pub struct LatestReleaseQuery {
    #[schema(example = "android")]
    pub platform: String,
    #[schema(example = 1)]
    pub current_build: Option<u32>,
    #[serde(default)]
    #[schema(example = "0.1.2")]
    pub current_version: Option<String>,
    #[schema(example = "")]
    pub current_ota_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ReleaseMetadata {
    pub id: Uuid,
    #[schema(example = "android")]
    pub platform: String,
    #[schema(example = "0.2.0")]
    pub version_name: String,
    #[schema(example = 2)]
    pub build_number: u32,
    #[schema(example = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")]
    pub sha256: String,
    #[schema(example = "http://localhost:4433/releases/artifacts/familion-android-b2.apk")]
    pub download_url: String,
    #[schema(example = false)]
    pub is_mandatory: bool,
    #[schema(example = "Bug fixes and faster offline sync.")]
    pub release_notes_en: String,
    #[schema(example = "Ibikosorwa byihutisha ihuza ry'amakuru.")]
    pub release_notes_rw: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct LatestReleaseResponse {
    #[schema(example = true)]
    pub has_binary_update: bool,
    pub latest_release: Option<ReleaseMetadata>,
    #[schema(example = true)]
    pub has_ota_update: bool,
    #[schema(example = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")]
    pub ota_bundle_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OtaBundleResponse {
    #[schema(example = 2)]
    pub bundle_version: i32,
    #[schema(example = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")]
    pub bundle_hash: String,
    pub en_json: serde_json::Value,
    pub rw_json: serde_json::Value,
    pub validation_rules: serde_json::Value,
    pub feature_flags: serde_json::Value,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PublishReleasePayload {
    #[schema(example = "android")]
    pub platform: String,
    #[serde(alias = "version")]
    #[schema(example = "0.2.0")]
    pub version_name: String,
    #[schema(example = 2)]
    pub build_number: Option<u32>,
    #[serde(alias = "sha256_checksum")]
    #[schema(example = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")]
    pub sha256: Option<String>,
    #[schema(example = "http://localhost:4433/releases/artifacts/familion-android-b2.apk")]
    pub download_url: Option<String>,
    #[schema(example = false)]
    pub is_mandatory: Option<bool>,
    #[schema(example = "Performance improvements and bug fixes.")]
    pub release_notes_en: Option<String>,
    #[schema(example = "Gutezimbere imikorere no gukosora ibibazo.")]
    pub release_notes_rw: Option<String>,
    pub en_json: Option<serde_json::Value>,
    pub rw_json: Option<serde_json::Value>,
    pub validation_rules: Option<serde_json::Value>,
    pub feature_flags: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct PublishReleaseResponse {
    #[schema(example = "published")]
    pub status: String,
    pub id: Uuid,
    #[schema(example = "android")]
    pub platform: String,
    #[schema(example = "0.2.0")]
    pub version_name: String,
    #[schema(example = 2)]
    pub build_number: u32,
    #[schema(example = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")]
    pub sha256: String,
    #[schema(example = "http://localhost:4433/releases/artifacts/familion-android-b2.apk")]
    pub download_url: String,
    #[schema(example = false)]
    pub is_mandatory: bool,
}

#[derive(Debug, Deserialize, IntoParams, ToSchema)]
pub struct CheckReleaseQuery {
    #[schema(example = "WINDOWS")]
    pub platform: String,
    #[schema(example = "0.1.0")]
    pub current_version: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CheckReleaseResponse {
    pub update_available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub is_mandatory: bool,
    pub download_url: Option<String>,
    pub sha256_checksum: Option<String>,
    pub release_notes: Option<String>,
    pub ota_bundle_version: i32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PublishOtaPayload {
    pub bundle_version: i32,
    #[serde(alias = "en_json")]
    pub translations_en_json: serde_json::Value,
    #[serde(alias = "rw_json")]
    pub translations_rw_json: serde_json::Value,
    pub feature_flags_json: serde_json::Value,
    pub validation_rules_json: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PublishOtaResponse {
    pub status: String,
    pub bundle_version: i32,
    pub bundle_hash: String,
}

pub fn normalize_platform(raw: &str) -> Option<String> {
    let lower = raw.trim().to_ascii_lowercase();
    if ALLOWED_PLATFORMS.contains(&lower.as_str()) {
        Some(lower)
    } else {
        None
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// Deep-merges `overlay` onto `base` for JSON objects without discarding omitted keys.
pub fn deep_merge_json(base: &mut serde_json::Value, overlay: &serde_json::Value) {
    match (base, overlay) {
        (serde_json::Value::Object(base_map), serde_json::Value::Object(overlay_map)) => {
            for (k, v) in overlay_map {
                match base_map.get_mut(k) {
                    Some(existing) if existing.is_object() && v.is_object() => {
                        deep_merge_json(existing, v);
                    }
                    _ => {
                        base_map.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (base_slot, overlay_val) if !overlay_val.is_null() => {
            *base_slot = overlay_val.clone();
        }
        _ => {}
    }
}

/// Produces deterministic sorted JSON so client & server compute identical SHA-256 hashes.
pub fn canonicalize_json(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(map) => {
            let mut entries: Vec<(&String, &serde_json::Value)> = map.iter().collect();
            entries.sort_by(|a, b| a.0.cmp(b.0));
            let mut sorted = serde_json::Map::new();
            for (k, v) in entries {
                sorted.insert(k.clone(), canonicalize_json(v));
            }
            serde_json::Value::Object(sorted)
        }
        serde_json::Value::Array(arr) => {
            serde_json::Value::Array(arr.iter().map(canonicalize_json).collect())
        }
        other => other.clone(),
    }
}

pub fn compute_ota_bundle_hash(
    en_json: &serde_json::Value,
    rw_json: &serde_json::Value,
    validation_rules: &serde_json::Value,
    feature_flags: &serde_json::Value,
) -> String {
    let canonical = canonicalize_json(&serde_json::json!({
        "en_json": en_json,
        "rw_json": rw_json,
        "validation_rules": validation_rules,
        "feature_flags": feature_flags,
    }));
    let bytes = serde_json::to_vec(&canonical).unwrap_or_default();
    sha256_hex(&bytes)
}

pub fn default_validation_rules() -> serde_json::Value {
    serde_json::json!({
        "max_transaction_amount_rwf": 1_000_000_000_i64,
        "min_password_length": 8,
        "require_handover_note": false
    })
}

pub fn merge_embedded_locale_bundle(
    embedded_str: &str,
    override_val: &serde_json::Value,
) -> serde_json::Value {
    let mut base = serde_json::from_str::<serde_json::Value>(embedded_str)
        .unwrap_or_else(|_| serde_json::json!({}));
    deep_merge_json(&mut base, override_val);
    base
}

pub fn embedded_defaults() -> (serde_json::Value, serde_json::Value) {
    let en = serde_json::from_str(EN_JSON).unwrap_or_else(|_| serde_json::json!({}));
    let rw = serde_json::from_str(RW_JSON).unwrap_or_else(|_| serde_json::json!({}));
    (en, rw)
}
