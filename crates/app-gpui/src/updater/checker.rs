#[cfg(feature = "native")]
use std::path::Path;
#[cfg(feature = "native")]
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use umuryango_i18n::Locale;
use umuryango_i18n::loader::{EN_JSON, RW_JSON, reload_bundle};
#[cfg(feature = "native")]
use uuid::Uuid;

use crate::db_facade::LocalDatabase;

#[cfg(feature = "native")]
use super::{LatestReleaseResponse, ReleaseMetadata, is_newer_release, verify_sha256_file};
use super::{OtaBundlePayload, RuntimeAppRules, compute_ota_bundle_hash, deep_merge_json};

pub const OTA_CACHE_KEY: &str = "updater.ota_bundle_json";
pub const OTA_HASH_KEY: &str = "updater.ota_bundle_hash";
pub const DISMISSED_RELEASE_KEY: &str = "updater.dismissed_release";

#[cfg(feature = "native")]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct PersistedDismissedRelease {
    version: String,
    build_number: u32,
}
pub const DEFAULT_GITHUB_RELEASE_MANIFEST_URL: &str =
    "https://github.com/brunorwanda4/familion/releases/latest/download/release-manifest.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManifestPlatformRelease {
    pub platform: String,
    pub version_name: String,
    pub build_number: u32,
    pub sha256: String,
    pub download_url: String,
    #[serde(default)]
    pub is_mandatory: bool,
    #[serde(default)]
    pub release_notes_en: String,
    #[serde(default)]
    pub release_notes_rw: String,
    #[serde(default = "Utc::now")]
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StaticReleaseManifest {
    pub version_name: String,
    pub build_number: u32,
    #[serde(default)]
    pub is_mandatory: bool,
    #[serde(default)]
    pub ota_bundle_url: Option<String>,
    #[serde(default)]
    pub ota_bundle_hash: String,
    #[serde(default)]
    pub platforms: std::collections::HashMap<String, ManifestPlatformRelease>,
}

#[cfg(feature = "native")]
#[derive(Debug, Clone)]
pub struct UpdateCheckOutcome {
    pub release: LatestReleaseResponse,
    pub ota_bundle_url: Option<String>,
}

#[cfg(feature = "native")]
pub fn resolve_release_manifest_url() -> String {
    std::env::var("FAMILION_RELEASE_MANIFEST_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            option_env!("FAMILION_RELEASE_MANIFEST_URL")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
        })
        .unwrap_or_else(|| DEFAULT_GITHUB_RELEASE_MANIFEST_URL.to_string())
}

#[cfg(feature = "native")]
impl StaticReleaseManifest {
    pub fn to_latest_response(
        &self,
        platform: &str,
        current_build: u32,
        current_version: &str,
        current_ota_hash: Option<&str>,
    ) -> LatestReleaseResponse {
        let plat_entry = self.platforms.get(platform).or_else(|| {
            self.platforms
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(platform))
                .map(|(_, v)| v)
        });

        let latest_release = plat_entry.map(|entry| ReleaseMetadata {
            id: Uuid::new_v4(),
            platform: entry.platform.clone(),
            version_name: entry.version_name.clone(),
            build_number: entry.build_number,
            sha256: entry.sha256.clone(),
            download_url: entry.download_url.clone(),
            is_mandatory: entry.is_mandatory || self.is_mandatory,
            release_notes_en: entry.release_notes_en.clone(),
            release_notes_rw: entry.release_notes_rw.clone(),
            created_at: entry.created_at,
        });

        let has_binary_update = latest_release.as_ref().is_some_and(|rel| {
            !rel.download_url.trim().is_empty()
                && is_newer_release(
                    current_build,
                    current_version,
                    rel.build_number,
                    &rel.version_name,
                )
        });

        let manifest_ota_hash = self.ota_bundle_hash.trim().to_string();
        let has_ota_url = self
            .ota_bundle_url
            .as_deref()
            .is_some_and(|u| !u.trim().is_empty());
        let has_ota_update = has_ota_url
            && !manifest_ota_hash.is_empty()
            && current_ota_hash
                .map(str::trim)
                .is_none_or(|curr| !curr.eq_ignore_ascii_case(&manifest_ota_hash));

        LatestReleaseResponse {
            has_binary_update,
            latest_release,
            has_ota_update,
            ota_bundle_hash: manifest_ota_hash,
        }
    }
}

/// Merges OTA locale overrides on top of embedded translations, verifies SHA-256,
/// hot-reloads `crates/i18n` in memory, and returns the updated runtime rules.
pub fn apply_ota_bundle_in_memory(
    payload: &OtaBundlePayload,
    expected_hash: Option<&str>,
) -> Result<(String, RuntimeAppRules), String> {
    let mut merged_en = serde_json::from_str::<serde_json::Value>(EN_JSON)
        .unwrap_or_else(|_| serde_json::json!({}));
    deep_merge_json(&mut merged_en, &payload.en_json);

    let mut merged_rw = serde_json::from_str::<serde_json::Value>(RW_JSON)
        .unwrap_or_else(|_| serde_json::json!({}));
    deep_merge_json(&mut merged_rw, &payload.rw_json);

    let mut merged_rules = serde_json::json!({
        "max_transaction_amount_rwf": 1_000_000_000_i64,
        "min_password_length": 8,
        "require_handover_note": false
    });
    deep_merge_json(&mut merged_rules, &payload.validation_rules);

    let computed_hash = compute_ota_bundle_hash(
        &merged_en,
        &merged_rw,
        &merged_rules,
        &payload.feature_flags,
    );

    if !payload.bundle_hash.trim().is_empty()
        && payload.bundle_hash.trim().to_ascii_lowercase() != computed_hash
    {
        return Err(format!(
            "OTA payload checksum mismatch: expected {}, got {}",
            payload.bundle_hash, computed_hash
        ));
    }

    if let Some(exp) = expected_hash.map(str::trim).filter(|s| !s.is_empty())
        && exp.to_ascii_lowercase() != computed_hash
    {
        return Err(format!(
            "OTA release hash mismatch: expected {exp}, got {computed_hash}"
        ));
    }

    let en_str = serde_json::to_string(&merged_en).map_err(|e| e.to_string())?;
    let rw_str = serde_json::to_string(&merged_rw).map_err(|e| e.to_string())?;
    reload_bundle(Locale::En, &en_str).map_err(|e| e.to_string())?;
    reload_bundle(Locale::Rw, &rw_str).map_err(|e| e.to_string())?;

    let rules = RuntimeAppRules::from_ota_values(&merged_rules, &payload.feature_flags);
    Ok((computed_hash, rules))
}

#[cfg(not(feature = "native"))]
pub fn restore_cached_ota_from_db(_db: &LocalDatabase) -> (Option<String>, RuntimeAppRules) {
    (None, RuntimeAppRules::default())
}

#[cfg(feature = "native")]
pub fn restore_cached_ota_from_db(db: &LocalDatabase) -> (Option<String>, RuntimeAppRules) {
    let Ok(Some(raw)) = db.get_config(OTA_CACHE_KEY) else {
        return (None, RuntimeAppRules::default());
    };
    let Ok(payload) = serde_json::from_str::<OtaBundlePayload>(&raw) else {
        return (None, RuntimeAppRules::default());
    };
    let expected = db.get_config(OTA_HASH_KEY).ok().flatten();
    match apply_ota_bundle_in_memory(&payload, expected.as_deref()) {
        Ok((hash, rules)) => (Some(hash), rules),
        Err(_) => (None, RuntimeAppRules::default()),
    }
}

pub fn save_dismissed_release_to_db(db: &LocalDatabase, release: Option<&(String, u32)>) {
    #[cfg(feature = "native")]
    {
        match release {
            Some((version, build_number)) => {
                if let Ok(json) = serde_json::to_string(&PersistedDismissedRelease {
                    version: version.clone(),
                    build_number: *build_number,
                }) {
                    let _ = db.set_config(DISMISSED_RELEASE_KEY, &json);
                }
            }
            None => {
                let _ = db.set_config(DISMISSED_RELEASE_KEY, "");
            }
        }
    }
    #[cfg(not(feature = "native"))]
    let _ = (db, release);
}

pub fn restore_dismissed_release_from_db(db: &LocalDatabase) -> Option<(String, u32)> {
    #[cfg(feature = "native")]
    {
        let Ok(Some(raw)) = db.get_config(DISMISSED_RELEASE_KEY) else {
            return None;
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        serde_json::from_str::<PersistedDismissedRelease>(trimmed)
            .ok()
            .filter(|d| !d.version.trim().is_empty())
            .map(|d| (d.version, d.build_number))
    }
    #[cfg(not(feature = "native"))]
    {
        let _ = db;
        None
    }
}

#[cfg(feature = "native")]
pub async fn fetch_latest_release(
    api_base_url: &str,
    platform: &str,
    current_build: u32,
    current_version: &str,
    current_ota_hash: Option<&str>,
) -> Result<LatestReleaseResponse, String> {
    let base = api_base_url.trim_end_matches('/');
    let clean_ver = current_version.trim().trim_start_matches(['v', 'V']);
    let mut url = format!(
        "{base}/api/v1/releases/latest?platform={platform}&current_build={current_build}&current_version={clean_ver}"
    );
    if let Some(hash) = current_ota_hash.map(str::trim).filter(|s| !s.is_empty()) {
        url.push_str("&current_ota_hash=");
        url.push_str(hash);
    }

    let client = reqwest::Client::builder()
        .user_agent("Familion-Updater/1.0")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Update check failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Server returned status {}", resp.status()));
    }

    resp.json::<LatestReleaseResponse>()
        .await
        .map_err(|e| format!("Invalid release response JSON: {e}"))
}

#[cfg(feature = "native")]
pub async fn fetch_latest_from_manifest(
    manifest_url: &str,
    platform: &str,
    current_build: u32,
    current_version: &str,
    current_ota_hash: Option<&str>,
) -> Result<UpdateCheckOutcome, String> {
    let client = reqwest::Client::builder()
        .user_agent("Familion-Updater/1.0")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(manifest_url)
        .send()
        .await
        .map_err(|e| format!("Release manifest check failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Manifest returned status {}", resp.status()));
    }

    let manifest = resp
        .json::<StaticReleaseManifest>()
        .await
        .map_err(|e| format!("Invalid release manifest JSON: {e}"))?;

    let release =
        manifest.to_latest_response(platform, current_build, current_version, current_ota_hash);
    Ok(UpdateCheckOutcome {
        release,
        ota_bundle_url: manifest
            .ota_bundle_url
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty()),
    })
}

#[cfg(feature = "native")]
pub fn pick_preferred_update_outcome(
    api_res: Result<LatestReleaseResponse, String>,
    manifest_res: Result<UpdateCheckOutcome, String>,
) -> Result<UpdateCheckOutcome, String> {
    match (api_res, manifest_res) {
        (Ok(api), Ok(manifest)) => {
            let api_rel = api
                .latest_release
                .as_ref()
                .filter(|_| api.has_binary_update);
            let man_rel = manifest
                .release
                .latest_release
                .as_ref()
                .filter(|_| manifest.release.has_binary_update);

            let prefer_manifest = match (api_rel, man_rel) {
                (None, Some(_)) => true,
                (Some(_), None) => false,
                (Some(a), Some(m)) => {
                    is_newer_release(
                        a.build_number,
                        &a.version_name,
                        m.build_number,
                        &m.version_name,
                    ) || (!is_newer_release(
                        m.build_number,
                        &m.version_name,
                        a.build_number,
                        &a.version_name,
                    ) && m.build_number > a.build_number)
                }
                (None, None) => !api.has_ota_update && manifest.release.has_ota_update,
            };

            if prefer_manifest {
                Ok(manifest)
            } else {
                Ok(UpdateCheckOutcome {
                    release: api,
                    ota_bundle_url: None,
                })
            }
        }
        (Ok(api), Err(_)) => Ok(UpdateCheckOutcome {
            release: api,
            ota_bundle_url: None,
        }),
        (Err(_), Ok(manifest)) => Ok(manifest),
        (Err(api_err), Err(man_err)) => Err(format!("{man_err} ({api_err})")),
    }
}

#[cfg(feature = "native")]
pub async fn fetch_updates_combined(
    api_base_url: &str,
    platform: &str,
    current_build: u32,
    current_version: &str,
    current_ota_hash: Option<&str>,
) -> Result<UpdateCheckOutcome, String> {
    let manifest_url = resolve_release_manifest_url();
    let skip_api = cfg!(target_os = "android") && crate::api_bridge::is_loopback_url(api_base_url);

    let manifest_fut = fetch_latest_from_manifest(
        &manifest_url,
        platform,
        current_build,
        current_version,
        current_ota_hash,
    );

    if skip_api {
        return manifest_fut.await;
    }

    let api_fut = fetch_latest_release(
        api_base_url,
        platform,
        current_build,
        current_version,
        current_ota_hash,
    );
    let (api_res, manifest_res) = tokio::join!(api_fut, manifest_fut);
    pick_preferred_update_outcome(api_res, manifest_res)
}

#[cfg(feature = "native")]
pub async fn fetch_and_apply_ota_bundle(
    api_base_url: &str,
    expected_hash: Option<&str>,
    db: Option<&Arc<Mutex<LocalDatabase>>>,
) -> Result<(String, RuntimeAppRules), String> {
    let url = format!(
        "{}/api/v1/releases/ota-bundle",
        api_base_url.trim_end_matches('/')
    );
    fetch_and_apply_ota_bundle_from_url(&url, expected_hash, db).await
}

#[cfg(feature = "native")]
pub async fn fetch_and_apply_ota_bundle_from_url(
    url: &str,
    expected_hash: Option<&str>,
    db: Option<&Arc<Mutex<LocalDatabase>>>,
) -> Result<(String, RuntimeAppRules), String> {
    let client = reqwest::Client::builder()
        .user_agent("Familion-Updater/1.0")
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("OTA fetch failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("OTA endpoint returned status {}", resp.status()));
    }

    let payload = resp
        .json::<OtaBundlePayload>()
        .await
        .map_err(|e| format!("Invalid OTA bundle JSON: {e}"))?;

    let (applied_hash, rules) = apply_ota_bundle_in_memory(&payload, expected_hash)?;

    if let Some(db_arc) = db
        && let Ok(serialized) = serde_json::to_string(&payload)
        && let Ok(locked) = db_arc.lock()
    {
        let _ = locked.set_config(OTA_CACHE_KEY, &serialized);
        let _ = locked.set_config(OTA_HASH_KEY, &applied_hash);
    }

    Ok((applied_hash, rules))
}

#[cfg(feature = "native")]
pub async fn stream_download_to_file(
    url: &str,
    dest_path: &Path,
    expected_sha256: &str,
    on_progress: &(dyn Fn(f32) + Send + Sync),
) -> Result<(), String> {
    use tokio::io::AsyncWriteExt;

    if let Some(parent) = dest_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Failed to create download directory: {e}"))?;
    }

    let client = reqwest::Client::builder()
        .user_agent("Familion-Updater/1.0")
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Download request failed: {e}"))?;

    if !response.status().is_success() {
        return Err(format!(
            "Download server returned status {}",
            response.status()
        ));
    }

    let total_bytes = response.content_length().unwrap_or(0);
    let mut downloaded: u64 = 0;

    let mut file = tokio::fs::File::create(dest_path)
        .await
        .map_err(|e| format!("Failed to create staged update file: {e}"))?;

    on_progress(0.0);
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("Error reading download stream: {e}"))?
    {
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Failed to write update chunk: {e}"))?;
        downloaded = downloaded.saturating_add(chunk.len() as u64);
        if total_bytes > 0 {
            let pct = (downloaded as f32 / total_bytes as f32).clamp(0.0, 1.0);
            on_progress(pct);
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("Failed to flush downloaded file: {e}"))?;
    drop(file);

    on_progress(1.0);
    verify_sha256_file(dest_path, expected_sha256)?;
    Ok(())
}
