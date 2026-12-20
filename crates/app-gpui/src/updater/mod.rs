#[cfg(target_os = "android")]
pub mod android;
pub mod checker;
pub mod ui;
#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(test)]
mod tests;

#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use chrono::{DateTime, Utc};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tracing::info;
use umuryango_core_domain::realtime::RealtimeEvent;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn current_build_number() -> u32 {
    option_env!("FAMILION_BUILD_NUMBER")
        .or_else(|| option_env!("UMURYANGO_BUILD_NUMBER"))
        .and_then(|s| s.trim().parse::<u32>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(1)
}

pub const fn active_platform_id() -> &'static str {
    if cfg!(target_arch = "wasm32") {
        "web"
    } else if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeAppRules {
    pub max_transaction_amount_rwf: i64,
    pub min_password_length: usize,
    pub require_handover_note: bool,
    pub feature_flags: serde_json::Value,
}

impl Default for RuntimeAppRules {
    fn default() -> Self {
        Self {
            max_transaction_amount_rwf: 1_000_000_000,
            min_password_length: 8,
            require_handover_note: false,
            feature_flags: serde_json::json!({}),
        }
    }
}

impl RuntimeAppRules {
    pub fn from_ota_values(rules: &serde_json::Value, flags: &serde_json::Value) -> Self {
        let mut out = Self {
            feature_flags: flags.clone(),
            ..Self::default()
        };
        if let Some(max_amt) = rules
            .get("max_transaction_amount_rwf")
            .and_then(|v| v.as_i64())
            && max_amt > 0
        {
            out.max_transaction_amount_rwf = max_amt;
        }
        if let Some(min_pw) = rules.get("min_password_length").and_then(|v| v.as_u64())
            && min_pw >= 4
        {
            out.min_password_length = min_pw as usize;
        }
        if let Some(req_note) = rules.get("require_handover_note").and_then(|v| v.as_bool()) {
            out.require_handover_note = req_note;
        }
        out
    }

    pub fn is_flag_enabled(&self, flag_name: &str) -> bool {
        self.feature_flags
            .get(flag_name)
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReleaseMetadata {
    pub id: uuid::Uuid,
    pub platform: String,
    pub version_name: String,
    pub build_number: u32,
    pub sha256: String,
    pub download_url: String,
    pub is_mandatory: bool,
    pub release_notes_en: String,
    pub release_notes_rw: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LatestReleaseResponse {
    pub has_binary_update: bool,
    pub latest_release: Option<ReleaseMetadata>,
    pub has_ota_update: bool,
    pub ota_bundle_hash: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OtaBundlePayload {
    pub bundle_version: i32,
    pub bundle_hash: String,
    pub en_json: serde_json::Value,
    pub rw_json: serde_json::Value,
    pub validation_rules: serde_json::Value,
    pub feature_flags: serde_json::Value,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate {
        checked_at: DateTime<Utc>,
    },
    Available {
        version: String,
        build_number: u32,
        download_url: String,
        sha256_checksum: String,
        is_mandatory: bool,
        release_notes: String,
    },
    Downloading {
        version: String,
        progress: f32,
        is_mandatory: bool,
    },
    Verifying {
        version: String,
        is_mandatory: bool,
    },
    Installing {
        version: String,
        is_mandatory: bool,
    },
    ReadyToRestart {
        version: String,
        is_mandatory: bool,
        is_android: bool,
    },
    Failed {
        error: String,
        is_mandatory: bool,
    },
}

impl UpdateStatus {
    pub const fn is_mandatory(&self) -> bool {
        match self {
            Self::Available { is_mandatory, .. }
            | Self::Downloading { is_mandatory, .. }
            | Self::Verifying { is_mandatory, .. }
            | Self::Installing { is_mandatory, .. }
            | Self::ReadyToRestart { is_mandatory, .. }
            | Self::Failed { is_mandatory, .. } => *is_mandatory,
            Self::Idle | Self::Checking | Self::UpToDate { .. } => false,
        }
    }

    pub const fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Checking
                | Self::Downloading { .. }
                | Self::Verifying { .. }
                | Self::Installing { .. }
        )
    }
}

pub struct AppUpdater {
    pub current_version: String,
    pub current_build: u32,
    pub platform: &'static str,
    pub status: UpdateStatus,
    pub ota_bundle_hash: Option<String>,
    pub last_checked_at: Option<DateTime<Utc>>,
    pub pending_release: Option<ReleaseMetadata>,
    pub dismissed_release: Option<(String, u32)>,
}

impl AppUpdater {
    pub fn new(current_version: impl Into<String>) -> Self {
        Self {
            current_version: current_version.into(),
            current_build: current_build_number(),
            platform: active_platform_id(),
            status: UpdateStatus::Idle,
            ota_bundle_hash: None,
            last_checked_at: None,
            pending_release: None,
            dismissed_release: None,
        }
    }

    pub fn is_release_dismissed(&self, version: &str, build_number: u32) -> bool {
        self.dismissed_release.as_ref().is_some_and(|(v, b)| {
            versions_match(v, version) && (*b == 0 || build_number == 0 || *b >= build_number)
        })
    }

    pub fn dismiss_current_update(&mut self) {
        if self.status.is_mandatory() {
            return;
        }
        let dismissed = match &self.status {
            UpdateStatus::Available {
                version,
                build_number,
                ..
            } => {
                let build = self
                    .pending_release
                    .as_ref()
                    .filter(|r| versions_match(&r.version_name, version))
                    .map(|r| r.build_number)
                    .unwrap_or(*build_number);
                Some((version.clone(), build))
            }
            UpdateStatus::Downloading { version, .. }
            | UpdateStatus::ReadyToRestart { version, .. } => {
                let build = self
                    .pending_release
                    .as_ref()
                    .filter(|r| versions_match(&r.version_name, version))
                    .map(|r| r.build_number)
                    .unwrap_or(0);
                Some((version.clone(), build))
            }
            UpdateStatus::Failed { .. } => self
                .pending_release
                .as_ref()
                .map(|r| (r.version_name.clone(), r.build_number)),
            _ => None,
        };
        if let Some(rel) = dismissed {
            self.dismissed_release = Some(rel);
        }
        self.status = UpdateStatus::Idle;
    }

    /// Reacts to real-time broadcast events from the Actix-web WebSocket hub.
    pub fn handle_realtime_event(&mut self, event: &RealtimeEvent) {
        if let RealtimeEvent::AppUpdateAvailable {
            version,
            platform,
            is_mandatory,
        } = event
            && (platform.eq_ignore_ascii_case(self.platform)
                || platform.eq_ignore_ascii_case("ALL")
                || platform.eq_ignore_ascii_case("OTA"))
        {
            info!(
                version = %version,
                is_mandatory = *is_mandatory,
                "Realtime update broadcast received"
            );
            if !platform.eq_ignore_ascii_case("OTA") {
                if !is_version_newer(&self.current_version, version) {
                    return;
                }
                if !*is_mandatory
                    && self
                        .dismissed_release
                        .as_ref()
                        .is_some_and(|(v, _)| versions_match(v, version))
                {
                    return;
                }
                let known_build = self
                    .pending_release
                    .as_ref()
                    .filter(|r| versions_match(&r.version_name, version))
                    .map(|r| r.build_number)
                    .unwrap_or(0);
                self.status = UpdateStatus::Available {
                    version: version.clone(),
                    build_number: known_build,
                    download_url: String::new(),
                    sha256_checksum: String::new(),
                    is_mandatory: *is_mandatory,
                    release_notes: String::new(),
                };
            }
        }
    }
}

fn versions_match(a: &str, b: &str) -> bool {
    let clean_a = a.trim().trim_start_matches(['v', 'V']);
    let clean_b = b.trim().trim_start_matches(['v', 'V']);
    !clean_a.is_empty() && clean_a.eq_ignore_ascii_case(clean_b)
}

pub fn is_version_newer(current_version: &str, latest_version: &str) -> bool {
    let clean_curr = current_version.trim().trim_start_matches(['v', 'V']);
    let clean_latest = latest_version.trim().trim_start_matches(['v', 'V']);
    match (Version::parse(clean_curr), Version::parse(clean_latest)) {
        (Ok(curr), Ok(latest)) => latest > curr,
        _ => false,
    }
}

pub fn is_newer_release(
    current_build: u32,
    current_version: &str,
    latest_build: u32,
    latest_version: &str,
) -> bool {
    let clean_curr = current_version.trim().trim_start_matches(['v', 'V']);
    let clean_latest = latest_version.trim().trim_start_matches(['v', 'V']);
    match (Version::parse(clean_curr), Version::parse(clean_latest)) {
        (Ok(curr), Ok(latest)) => latest > curr,
        _ => !versions_match(clean_curr, clean_latest) && latest_build > current_build,
    }
}

pub fn sha256_hex_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

pub fn verify_sha256_bytes(bytes: &[u8], expected_hex: &str) -> Result<String, String> {
    let actual = sha256_hex_bytes(bytes);
    let expected = expected_hex.trim().to_ascii_lowercase();
    if !expected.is_empty() && actual != expected {
        return Err(format!(
            "SHA-256 mismatch: expected {expected}, calculated {actual}"
        ));
    }
    Ok(actual)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn verify_sha256_file(path: &Path, expected_hex: &str) -> Result<String, String> {
    use std::io::Read;

    let mut file = std::fs::File::open(path).map_err(|e| format!("Failed to open file: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Failed to read downloaded file: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let actual = format!("{:x}", hasher.finalize());
    let expected = expected_hex.trim().to_ascii_lowercase();
    if !expected.is_empty() && actual != expected {
        return Err(format!(
            "SHA-256 mismatch: expected {expected}, calculated {actual}"
        ));
    }
    Ok(actual)
}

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
    sha256_hex_bytes(&bytes)
}
