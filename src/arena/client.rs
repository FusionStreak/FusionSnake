//! HTTP client for the Battlesnake Arena API.

use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue, RETRY_AFTER};
use std::time::Duration;

/// Attempts per request when the Arena answers `429`.
const MAX_ATTEMPTS: u32 = 3;
/// Wait after a `429` that has no usable `Retry-After`.
const DEFAULT_RETRY_AFTER: Duration = Duration::from_secs(60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// Why an Arena request failed.
#[derive(Debug)]
pub enum ArenaError {
    /// The Arena answered `404`.
    NotFound,
    /// Any other failure: transport, a non-2xx status, or an unreadable body.
    Http(String),
}

/// Authenticated Arena client. Every request sends the token and [`super::USER_AGENT`].
#[derive(Clone)]
pub struct ArenaClient {
    http: reqwest::Client,
    base_url: String,
}

impl ArenaClient {
    /// Builds a client for `base_url` (no trailing slash needed).
    ///
    /// # Errors
    /// Returns a message if the token is not a valid header value or the client cannot be built.
    /// The message never contains the token.
    pub fn new(base_url: &str, token: &str) -> Result<Self, String> {
        let mut auth = HeaderValue::from_str(&format!("Bearer {token}"))
            .map_err(|_| "ARENA_API_TOKEN is not a valid HTTP header value".to_string())?;
        auth.set_sensitive(true);
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, auth);
        let http = reqwest::Client::builder()
            .default_headers(headers)
            .user_agent(super::USER_AGENT)
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|e| format!("failed to build Arena HTTP client: {e}"))?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
        })
    }

    /// `GET`s `path_and_query` (starting with `/`) and parses the body as JSON.
    ///
    /// A `429` waits for `Retry-After` and retries, up to [`MAX_ATTEMPTS`] attempts in all.
    ///
    /// # Errors
    /// [`ArenaError::NotFound`] on `404`, otherwise [`ArenaError::Http`] for any failure.
    pub async fn get_json(&self, path_and_query: &str) -> Result<serde_json::Value, ArenaError> {
        let url = format!("{}{path_and_query}", self.base_url);
        let mut attempt = 1;
        loop {
            let res = self
                .http
                .get(&url)
                .send()
                .await
                .map_err(|e| ArenaError::Http(format!("GET {path_and_query}: {e}")))?;
            match res.status() {
                StatusCode::NOT_FOUND => return Err(ArenaError::NotFound),
                StatusCode::TOO_MANY_REQUESTS if attempt >= MAX_ATTEMPTS => {
                    return Err(ArenaError::Http(format!(
                        "GET {path_and_query}: still rate limited after {MAX_ATTEMPTS} attempts"
                    )));
                }
                StatusCode::TOO_MANY_REQUESTS => {
                    let wait = retry_after(res.headers()).unwrap_or(DEFAULT_RETRY_AFTER);
                    log::warn!(
                        "Arena rate limited GET {path_and_query}; retrying in {}s",
                        wait.as_secs()
                    );
                    tokio::time::sleep(wait).await;
                    attempt += 1;
                }
                s if s.is_success() => {
                    return res.json().await.map_err(|e| {
                        ArenaError::Http(format!("GET {path_and_query}: bad JSON: {e}"))
                    });
                }
                s => return Err(ArenaError::Http(format!("GET {path_and_query}: {s}"))),
            }
        }
    }
}

/// `Retry-After` in seconds. HTTP-date values are not supported and fall back to the default.
fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    headers
        .get(RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::{App, HttpRequest, HttpResponse, HttpServer, web};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Starts a fake Arena on an ephemeral port and returns its base URL.
    fn serve<F>(routes: F) -> String
    where
        F: Fn(&mut web::ServiceConfig) + Clone + Send + 'static,
    {
        let server = HttpServer::new(move || App::new().configure(routes.clone()))
            .workers(1)
            .bind(("127.0.0.1", 0))
            .unwrap();
        let addr = server.addrs()[0];
        actix_web::rt::spawn(server.run());
        format!("http://{addr}")
    }

    #[actix_web::test]
    async fn sends_token_and_user_agent() {
        let base = serve(|cfg| {
            cfg.route(
                "/echo",
                web::get().to(|req: HttpRequest| async move {
                    let header = |name: &str| {
                        req.headers()
                            .get(name)
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or_default()
                            .to_owned()
                    };
                    HttpResponse::Ok().json(serde_json::json!({
                        "authorization": header("authorization"),
                        "user-agent": header("user-agent"),
                    }))
                }),
            );
        });
        let client = ArenaClient::new(&base, "tok").unwrap();
        let body = client.get_json("/echo").await.unwrap();
        assert_eq!(body["authorization"], "Bearer tok");
        assert!(
            body["user-agent"]
                .as_str()
                .unwrap()
                .contains("FusionStreak")
        );
    }

    #[actix_web::test]
    async fn not_found_maps_to_not_found() {
        let base = serve(|cfg| {
            cfg.route(
                "/api/games/x",
                web::get().to(|| async { HttpResponse::NotFound().finish() }),
            );
        });
        let client = ArenaClient::new(&base, "tok").unwrap();
        assert!(matches!(
            client.get_json("/api/games/x").await,
            Err(ArenaError::NotFound)
        ));
    }

    #[actix_web::test]
    async fn other_errors_map_to_http() {
        let base = serve(|cfg| {
            cfg.route(
                "/boom",
                web::get().to(|| async { HttpResponse::InternalServerError().finish() }),
            );
        });
        let client = ArenaClient::new(&base, "tok").unwrap();
        assert!(matches!(
            client.get_json("/boom").await,
            Err(ArenaError::Http(_))
        ));
    }

    #[actix_web::test]
    async fn retries_after_429() {
        let hits = Arc::new(AtomicUsize::new(0));
        let counter = hits.clone();
        let base = serve(move |cfg| {
            let counter = counter.clone();
            cfg.route(
                "/limited",
                web::get().to(move || {
                    let counter = counter.clone();
                    async move {
                        if counter.fetch_add(1, Ordering::SeqCst) == 0 {
                            HttpResponse::TooManyRequests()
                                .insert_header(("Retry-After", "0"))
                                .finish()
                        } else {
                            HttpResponse::Ok().json(serde_json::json!({"ok": true}))
                        }
                    }
                }),
            );
        });
        let client = ArenaClient::new(&base, "tok").unwrap();
        let body = client.get_json("/limited").await.unwrap();
        assert_eq!(body["ok"], true);
        assert_eq!(hits.load(Ordering::SeqCst), 2);
    }

    #[actix_web::test]
    async fn gives_up_after_max_429s() {
        let hits = Arc::new(AtomicUsize::new(0));
        let counter = hits.clone();
        let base = serve(move |cfg| {
            let counter = counter.clone();
            cfg.route(
                "/limited",
                web::get().to(move || {
                    counter.fetch_add(1, Ordering::SeqCst);
                    async {
                        HttpResponse::TooManyRequests()
                            .insert_header(("Retry-After", "0"))
                            .finish()
                    }
                }),
            );
        });
        let client = ArenaClient::new(&base, "tok").unwrap();
        let err = client.get_json("/limited").await.unwrap_err();
        assert!(matches!(err, ArenaError::Http(m) if m.contains("still rate limited")));
        assert_eq!(hits.load(Ordering::SeqCst), 3);
    }
}
