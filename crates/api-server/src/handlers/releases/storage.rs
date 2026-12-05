use std::env;
use std::path::{Path, PathBuf};

use actix_web::{HttpRequest, HttpResponse};
use futures_util::stream;
use sha2::{Digest, Sha256};
use tokio::io::AsyncReadExt;
use umuryango_i18n::{Locale, t};

use crate::error::ApiError;

pub fn artifacts_dir() -> PathBuf {
    env::var("RELEASES_ARTIFACTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/releases/artifacts"))
}

pub fn verify_release_token(req: &HttpRequest) -> bool {
    let release_token = env::var("RELEASE_TOKEN")
        .ok()
        .filter(|v| !v.trim().is_empty());
    let admin_secret = env::var("ADMIN_SECRET")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "super_admin_secret_key_ci_cd_umuryango".to_string());

    let expected_tokens: Vec<String> = match release_token {
        Some(rt) => vec![rt, admin_secret],
        None => vec![admin_secret],
    };

    if let Some(h) = req
        .headers()
        .get("X-Release-Token")
        .and_then(|v| v.to_str().ok())
        && expected_tokens.iter().any(|t| h.trim() == t)
    {
        return true;
    }

    if let Some(h) = req
        .headers()
        .get("X-Admin-Key")
        .and_then(|v| v.to_str().ok())
        && expected_tokens.iter().any(|t| h.trim() == t)
    {
        return true;
    }

    if let Some(h) = req
        .headers()
        .get(actix_web::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        && expected_tokens.iter().any(|t| h.trim() == t)
    {
        return true;
    }

    false
}

/// Validates an artifact filename to strictly block directory traversal (`..`, `/`, `\`).
pub fn sanitize_artifact_filename(raw: &str) -> Option<String> {
    let trimmed = Path::new(raw.trim())
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::trim)?;
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || raw.contains('/')
        || raw.contains('\\')
        || raw.contains("..")
        || trimmed.contains('\0')
    {
        return None;
    }
    let clean: String = trimmed
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .collect();
    if clean.is_empty() || clean.starts_with('.') {
        None
    } else {
        Some(clean)
    }
}

pub fn default_artifact_filename(platform: &str, build_number: u32) -> String {
    match platform {
        "android" => format!("umuryango-android-b{build_number}.apk"),
        "windows" => format!("umuryango-windows-b{build_number}.exe"),
        "ota" => format!("umuryango-ota-b{build_number}.json"),
        other => format!("umuryango-{other}-b{build_number}.bin"),
    }
}

pub fn resolve_public_artifact_url(req: &HttpRequest, filename: &str) -> String {
    if let Ok(base) = env::var("PUBLIC_BASE_URL") {
        let trimmed = base.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            return format!("{trimmed}/releases/artifacts/{filename}");
        }
    }
    let conn = req.connection_info();
    let scheme = conn.scheme();
    let host = conn.host();
    if !host.is_empty() {
        format!("{scheme}://{host}/releases/artifacts/{filename}")
    } else {
        format!("/releases/artifacts/{filename}")
    }
}

pub fn compute_bytes_sha256(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

pub fn artifact_content_type(filename: &str) -> &'static str {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".apk") {
        "application/vnd.android.package-archive"
    } else if lower.ends_with(".exe") {
        "application/vnd.microsoft.portable-executable"
    } else if lower.ends_with(".json") {
        "application/json"
    } else {
        "application/octet-stream"
    }
}

pub async fn stream_artifact_response(
    path: &Path,
    filename: &str,
    locale: Locale,
) -> Result<HttpResponse, ApiError> {
    let meta = tokio::fs::metadata(path).await.map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            ApiError::not_found(locale)
        } else {
            ApiError::internal(t(locale, "errors.internal_error"), locale)
        }
    })?;
    let total_len = meta.len();
    let file = tokio::fs::File::open(path).await.map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            ApiError::not_found(locale)
        } else {
            ApiError::internal(t(locale, "errors.internal_error"), locale)
        }
    })?;

    let body_stream = stream::unfold(file, |mut f| async move {
        let mut buf = vec![0u8; 64 * 1024];
        match f.read(&mut buf).await {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok::<_, std::io::Error>(actix_web::web::Bytes::from(buf)), f))
            }
            Err(e) => Some((Err(e), f)),
        }
    });

    Ok(HttpResponse::Ok()
        .content_type(artifact_content_type(filename))
        .insert_header(("Content-Length", total_len.to_string()))
        .insert_header((
            "Content-Disposition",
            format!("attachment; filename=\"{filename}\""),
        ))
        .insert_header(("Cache-Control", "public, max-age=3600"))
        .streaming(body_stream))
}
