//! Native HTTP client adapter for GPUI's `img(url)` remote image loader.
//!
//! By default, GPUI configures `NullHttpClient`, which rejects remote `https://`
//! URIs (such as Google OAuth profile pictures). This module adapts `reqwest`,
//! SQLite `cached_images`, and an in-memory cache to [`gpui_kit::http_client::HttpClient`],
//! so avatars and remote images continue rendering seamlessly when the app is offline.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::Duration;

use chrono::{DateTime, Utc};
use gpui_kit::http_client::http::HeaderValue;
use gpui_kit::http_client::{
    AsyncBody, HttpClient, Inner, RedirectPolicy, Request, Response, StatusCode, Url,
};
use reqwest::redirect;
use umuryango_storage_local::{ImageCacheRepository, LocalDatabase};

const IMAGE_REFRESH_AGE_SECS: i64 = 3600;

#[derive(Clone)]
struct CachedHttpEntry {
    content_type: Option<String>,
    status: u16,
    body: Vec<u8>,
    updated_at: DateTime<Utc>,
}

/// `gpui_kit::http_client::HttpClient` backed by `reqwest` and persistent SQLite image caching.
pub struct ReqwestHttpClient {
    follow_client: reqwest::Client,
    no_follow_client: reqwest::Client,
    db: Option<Arc<Mutex<LocalDatabase>>>,
    memory_cache: Arc<RwLock<HashMap<String, CachedHttpEntry>>>,
    runtime: OnceLock<Arc<tokio::runtime::Runtime>>,
    user_agent: HeaderValue,
}

impl Default for ReqwestHttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl ReqwestHttpClient {
    pub fn new() -> Self {
        Self::build_with_db(None)
    }

    pub fn with_db(db: Arc<Mutex<LocalDatabase>>) -> Self {
        Self::build_with_db(Some(db))
    }

    fn build_with_db(db: Option<Arc<Mutex<LocalDatabase>>>) -> Self {
        let user_agent = HeaderValue::from_static("Familion/0.1");
        let follow_client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(12))
            .redirect(redirect::Policy::limited(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let no_follow_client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(12))
            .redirect(redirect::Policy::none())
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            follow_client,
            no_follow_client,
            db,
            memory_cache: Arc::new(RwLock::new(HashMap::new())),
            runtime: OnceLock::new(),
            user_agent,
        }
    }

    fn runtime(&self) -> &Arc<tokio::runtime::Runtime> {
        self.runtime.get_or_init(|| {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(2)
                .thread_name("familion-gpui-http")
                .build()
                .expect("Failed to initialize Tokio runtime for GPUI HTTP client");
            Arc::new(rt)
        })
    }

    fn read_cached_entry(
        db: Option<&Arc<Mutex<LocalDatabase>>>,
        memory_cache: &RwLock<HashMap<String, CachedHttpEntry>>,
        url: &str,
    ) -> Option<CachedHttpEntry> {
        if let Ok(guard) = memory_cache.read()
            && let Some(entry) = guard.get(url)
        {
            return Some(entry.clone());
        }
        if let Some(db_arc) = db
            && let Ok(locked) = db_arc.lock()
            && let Ok(Some(saved)) = ImageCacheRepository::new(&locked).get_image(url)
        {
            let entry = CachedHttpEntry {
                content_type: saved.content_type,
                status: saved.status,
                body: saved.body,
                updated_at: saved.updated_at,
            };
            if let Ok(mut guard) = memory_cache.write() {
                guard.insert(url.to_string(), entry.clone());
            }
            return Some(entry);
        }
        None
    }

    fn store_cached_entry(
        db: Option<&Arc<Mutex<LocalDatabase>>>,
        memory_cache: &RwLock<HashMap<String, CachedHttpEntry>>,
        url: &str,
        content_type: Option<&str>,
        status: u16,
        body: &[u8],
    ) {
        if body.is_empty() {
            return;
        }
        let entry = CachedHttpEntry {
            content_type: content_type.map(ToOwned::to_owned),
            status,
            body: body.to_vec(),
            updated_at: Utc::now(),
        };
        if let Ok(mut guard) = memory_cache.write() {
            guard.insert(url.to_string(), entry);
        }
        if let Some(db_arc) = db
            && let Ok(locked) = db_arc.lock()
        {
            let _ = ImageCacheRepository::new(&locked).save_image(url, content_type, status, body);
        }
    }

    fn build_cached_response(entry: &CachedHttpEntry) -> anyhow::Result<Response<AsyncBody>> {
        let status = StatusCode::from_u16(entry.status).unwrap_or(StatusCode::OK);
        let mut out = Response::builder().status(status);
        if let Some(ref ct) = entry.content_type {
            out = out.header("content-type", ct.as_str());
        }
        out.body(AsyncBody::from(entry.body.clone()))
            .map_err(|err| anyhow::anyhow!("failed building cached HTTP response: {err}"))
    }
}

impl HttpClient for ReqwestHttpClient {
    fn user_agent(&self) -> Option<&HeaderValue> {
        Some(&self.user_agent)
    }

    fn proxy(&self) -> Option<&Url> {
        None
    }

    fn send(
        &self,
        req: Request<AsyncBody>,
    ) -> Pin<Box<dyn Future<Output = anyhow::Result<Response<AsyncBody>>> + Send + 'static>> {
        let (parts, body) = req.into_parts();
        let follow = !matches!(
            parts.extensions.get::<RedirectPolicy>(),
            Some(RedirectPolicy::NoFollow)
        );
        let client = if follow {
            self.follow_client.clone()
        } else {
            self.no_follow_client.clone()
        };
        let rt = Arc::clone(self.runtime());
        let default_ua = self.user_agent.clone();
        let db = self.db.clone();
        let memory_cache = Arc::clone(&self.memory_cache);

        Box::pin(async move {
            let body_bytes = match body.0 {
                Inner::Empty => Vec::new(),
                Inner::Bytes(cursor) => cursor.into_inner().to_vec(),
                Inner::AsyncReader(_) => {
                    return Err(anyhow::anyhow!(
                        "streaming request bodies are not supported"
                    ));
                }
            };

            let url = parts.uri.to_string();
            let method = reqwest::Method::from_bytes(parts.method.as_str().as_bytes())
                .map_err(|err| anyhow::anyhow!("invalid HTTP method: {err}"))?;
            let is_cacheable_get = method == reqwest::Method::GET
                && (url.starts_with("https://") || url.starts_with("http://"));

            let cached = if is_cacheable_get {
                Self::read_cached_entry(db.as_ref(), &memory_cache, &url)
            } else {
                None
            };

            if let Some(ref entry) = cached {
                let age_secs = (Utc::now() - entry.updated_at).num_seconds();
                if is_cacheable_get && age_secs > IMAGE_REFRESH_AGE_SECS {
                    let refresh_client = client.clone();
                    let refresh_url = url.clone();
                    let refresh_ua = default_ua.clone();
                    let refresh_db = db.clone();
                    let refresh_mem = Arc::clone(&memory_cache);
                    rt.spawn(async move {
                        let mut builder = refresh_client.get(&refresh_url);
                        if let Ok(rval) =
                            reqwest::header::HeaderValue::from_bytes(refresh_ua.as_bytes())
                        {
                            builder = builder.header(reqwest::header::USER_AGENT, rval);
                        }
                        if let Ok(resp) = builder.send().await
                            && resp.status().is_success()
                        {
                            let status = resp.status().as_u16();
                            let content_type = resp
                                .headers()
                                .get(reqwest::header::CONTENT_TYPE)
                                .and_then(|v| v.to_str().ok())
                                .map(ToOwned::to_owned);
                            if let Ok(bytes) = resp.bytes().await {
                                Self::store_cached_entry(
                                    refresh_db.as_ref(),
                                    &refresh_mem,
                                    &refresh_url,
                                    content_type.as_deref(),
                                    status,
                                    &bytes,
                                );
                            }
                        }
                    });
                }
                return Self::build_cached_response(entry);
            }

            let cached_fallback = cached.clone();
            let (tx, rx) = tokio::sync::oneshot::channel::<anyhow::Result<Response<AsyncBody>>>();
            rt.spawn(async move {
                let res = async {
                    let mut builder = client.request(method, &url);
                    let mut has_ua = false;
                    for (name, val) in &parts.headers {
                        if name.as_str().eq_ignore_ascii_case("user-agent") {
                            has_ua = true;
                        }
                        if let Ok(rname) =
                            reqwest::header::HeaderName::from_bytes(name.as_str().as_bytes())
                            && let Ok(rval) =
                                reqwest::header::HeaderValue::from_bytes(val.as_bytes())
                        {
                            builder = builder.header(rname, rval);
                        }
                    }
                    if !has_ua
                        && let Ok(rval) =
                            reqwest::header::HeaderValue::from_bytes(default_ua.as_bytes())
                    {
                        builder = builder.header(reqwest::header::USER_AGENT, rval);
                    }
                    if !body_bytes.is_empty() {
                        builder = builder.body(body_bytes);
                    }

                    let resp = match builder.send().await {
                        Ok(resp) => resp,
                        Err(err) => {
                            if let Some(ref entry) = cached_fallback {
                                return Self::build_cached_response(entry);
                            }
                            return Err(anyhow::anyhow!("HTTP request failed: {err}"));
                        }
                    };
                    let status_u16 = resp.status().as_u16();
                    let status = StatusCode::from_u16(status_u16)
                        .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
                    let headers = resp.headers().clone();
                    let content_type = headers
                        .get(reqwest::header::CONTENT_TYPE)
                        .and_then(|v| v.to_str().ok())
                        .map(ToOwned::to_owned);
                    let bytes = match resp.bytes().await {
                        Ok(b) => b,
                        Err(err) => {
                            if let Some(ref entry) = cached_fallback {
                                return Self::build_cached_response(entry);
                            }
                            return Err(anyhow::anyhow!(
                                "failed reading HTTP response body: {err}"
                            ));
                        }
                    };

                    if is_cacheable_get && status.is_success() {
                        Self::store_cached_entry(
                            db.as_ref(),
                            &memory_cache,
                            &url,
                            content_type.as_deref(),
                            status_u16,
                            &bytes,
                        );
                    }

                    let mut out = Response::builder().status(status);
                    for (name, val) in &headers {
                        out = out.header(name.as_str(), val.as_bytes());
                    }
                    out.body(AsyncBody::from(bytes.to_vec()))
                        .map_err(|err| anyhow::anyhow!("failed building HTTP response: {err}"))
                }
                .await;
                let _ = tx.send(res);
            });

            rx.await
                .map_err(|_| anyhow::anyhow!("GPUI HTTP worker task terminated unexpectedly"))?
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reqwest_http_client_serves_sqlite_cached_image_offline() {
        let db = Arc::new(Mutex::new(LocalDatabase::open_in_memory().unwrap()));
        let url = "https://offline.invalid/avatars/alice.png";
        {
            let locked = db.lock().unwrap();
            ImageCacheRepository::new(&locked)
                .save_image(url, Some("image/png"), 200, b"\x89PNG\r\n\x1a\n")
                .unwrap();
        }

        let client = ReqwestHttpClient::with_db(Arc::clone(&db));
        let req = Request::get(url).body(AsyncBody::empty()).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let resp = rt
            .block_on(client.send(req))
            .expect("serve from SQLite cache");
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok()),
            Some("image/png")
        );
    }
}
