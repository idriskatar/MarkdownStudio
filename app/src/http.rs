//! GPUI `HttpClient` implementasyonu: uzak görselleri (PNG, JPEG, WebP, GIF, SVG,
//! `img.shields.io` rozetleri vb.) engellemeden indirir.

use std::sync::Arc;
use std::time::Duration;

use futures::future::{BoxFuture, FutureExt};
use gpui::http_client::{
    AsyncBody, HttpClient, RedirectPolicy, Request, RequestTimeout, Response, Url, http,
};
use reqwest::redirect::Policy as ReqwestRedirect;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(15);
const ACCEPT_IMAGES: &str =
    "image/svg+xml, image/png, image/webp, image/jpeg, image/gif, image/*;q=0.8, */*;q=0.5";

pub struct StudioHttpClient {
    user_agent: http::HeaderValue,
    client_follow_all: Arc<reqwest::blocking::Client>,
    client_no_follow: Arc<reqwest::blocking::Client>,
}

impl StudioHttpClient {
    pub fn new() -> Self {
        let ua_str = format!("MarkdownStudio/{}", env!("CARGO_PKG_VERSION"));
        let user_agent = http::HeaderValue::from_str(&ua_str)
            .unwrap_or_else(|_| http::HeaderValue::from_static("MarkdownStudio"));

        let build = |policy: ReqwestRedirect| {
            reqwest::blocking::Client::builder()
                .user_agent(&ua_str)
                .redirect(policy)
                .timeout(DEFAULT_TIMEOUT)
                .build()
                .expect("failed to build reqwest blocking client")
        };

        Self {
            user_agent,
            client_follow_all: Arc::new(build(ReqwestRedirect::limited(10))),
            client_no_follow: Arc::new(build(ReqwestRedirect::none())),
        }
    }
}

impl HttpClient for StudioHttpClient {
    fn user_agent(&self) -> Option<&http::HeaderValue> {
        Some(&self.user_agent)
    }

    fn proxy(&self) -> Option<&Url> {
        None
    }

    fn send(
        &self,
        req: Request<AsyncBody>,
    ) -> BoxFuture<'static, gpui::Result<Response<AsyncBody>>> {
        let (parts, _body) = req.into_parts();
        let uri = parts.uri.to_string();
        let method = parts.method;
        let headers = parts.headers;
        let timeout = parts
            .extensions
            .get::<RequestTimeout>()
            .map(|t| t.0)
            .unwrap_or(DEFAULT_TIMEOUT);
        let redirect_policy = parts
            .extensions
            .get::<RedirectPolicy>()
            .cloned()
            .unwrap_or_default();

        let client = match redirect_policy {
            RedirectPolicy::NoFollow => self.client_no_follow.clone(),
            RedirectPolicy::FollowAll | RedirectPolicy::FollowLimit(_) => {
                self.client_follow_all.clone()
            }
        };

        let (tx, rx) = futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            let result = (|| -> gpui::Result<Response<AsyncBody>> {
                let req_method = reqwest::Method::from_bytes(method.as_str().as_bytes())
                    .unwrap_or(reqwest::Method::GET);
                let mut builder = client.request(req_method, &uri).timeout(timeout);

                let mut has_accept = false;
                for (name, value) in &headers {
                    if name.as_str().eq_ignore_ascii_case("accept") {
                        has_accept = true;
                    }
                    if let Ok(val) = value.to_str() {
                        builder = builder.header(name.as_str(), val);
                    }
                }
                if !has_accept {
                    builder = builder.header("Accept", ACCEPT_IMAGES);
                }

                let resp = builder.send()?;
                let status = http::StatusCode::from_u16(resp.status().as_u16())
                    .unwrap_or(http::StatusCode::OK);
                let mut response_builder = Response::builder().status(status);
                for (name, value) in resp.headers() {
                    if let Ok(v) = http::HeaderValue::from_bytes(value.as_bytes()) {
                        response_builder = response_builder.header(name.as_str(), v);
                    }
                }
                let bytes = resp.bytes()?;
                let response = response_builder.body(AsyncBody::from(bytes.to_vec()))?;
                Ok(response)
            })();
            let _ = tx.send(result);
        });

        async move {
            rx.await
                .unwrap_or_else(|_| Err(std::io::Error::other("HTTP worker thread dropped").into()))
        }
        .boxed()
    }
}
