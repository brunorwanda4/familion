//! Native HTTP client adapter for GPUI's `img(url)` remote image loader.
//!
//! By default, GPUI configures `NullHttpClient`, which rejects remote `https://`
//! URIs (such as Google OAuth profile pictures). This module adapts `reqwest`
//! + a dedicated Tokio runtime to [`gpui_kit::http_client::HttpClient`].

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};

use gpui_kit::http_client::http::HeaderValue;
use gpui_kit::http_client::{
    AsyncBody, HttpClient, Inner, RedirectPolicy, Request, Response, StatusCode, Url,
};
use reqwest::redirect;

/// `gpui_kit::http_client::HttpClient` backed by `reqwest` on a shared Tokio runtime.
pub struct ReqwestHttpClient {
    follow_client: reqwest::Client,
    no_follow_client: reqwest::Client,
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
        let user_agent = HeaderValue::from_static("Familion/0.1");
        let follow_client = reqwest::Client::builder()
            .redirect(redirect::Policy::limited(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let no_follow_client = reqwest::Client::builder()
            .redirect(redirect::Policy::none())
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            follow_client,
            no_follow_client,
            runtime: OnceLock::new(),
            user_agent,
        }
    }

    fn runtime(&self) -> &Arc<tokio::runtime::Runtime> {
        self.runtime.get_or_init(|| {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(2)
                .thread_name("umuryango-gpui-http")
                .build()
                .expect("Failed to initialize Tokio runtime for GPUI HTTP client");
            Arc::new(rt)
        })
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

                    let resp = builder
                        .send()
                        .await
                        .map_err(|err| anyhow::anyhow!("HTTP request failed: {err}"))?;
                    let status = StatusCode::from_u16(resp.status().as_u16())
                        .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
                    let headers = resp.headers().clone();
                    let bytes = resp.bytes().await.map_err(|err| {
                        anyhow::anyhow!("failed reading HTTP response body: {err}")
                    })?;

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
