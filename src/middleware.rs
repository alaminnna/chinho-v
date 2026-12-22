//! Per-IP rate limiting and HTTP security headers middleware.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

#[derive(Clone)]
pub struct RateLimiter {
    inner: Arc<Mutex<LimiterState>>,
    max_requests: usize,
    window: Duration,
}

struct LimiterState {
    entries: HashMap<String, (usize, Instant)>,
    last_prune: Instant,
}

impl RateLimiter {
    pub fn new(max_requests: usize, window_secs: u64) -> Self {
        Self {
            inner: Arc::new(Mutex::new(LimiterState {
                entries: HashMap::new(),
                last_prune: Instant::now(),
            })),
            max_requests: max_requests.max(1),
            window: Duration::from_secs(window_secs.max(1)),
        }
    }

    pub fn check(&self, key: &str) -> Result<usize, u64> {
        let now = Instant::now();
        let mut state = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => return Ok(self.max_requests),
        };

        // Periodically prune expired buckets to keep RAM bounded on 512 MB instances.
        if now.duration_since(state.last_prune) >= self.window * 2 || state.entries.len() > 10_000 {
            let window = self.window;
            state
                .entries
                .retain(|_, (_, started)| now.duration_since(*started) < window);
            state.last_prune = now;
        }

        let entry = state
            .entries
            .entry(key.to_string())
            .or_insert((0, now));

        if now.duration_since(entry.1) >= self.window {
            *entry = (0, now);
        }

        if entry.0 >= self.max_requests {
            let retry_after = self
                .window
                .saturating_sub(now.duration_since(entry.1))
                .as_secs()
                .max(1);
            return Err(retry_after);
        }

        entry.0 += 1;
        Ok(self.max_requests - entry.0)
    }
}

fn client_ip_key(req: &Request) -> String {
    if let Some(xff) = req.headers().get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        if let Some(first) = xff.split(',').next().map(str::trim).filter(|s| !s.is_empty()) {
            return first.to_string();
        }
    }
    if let Some(xri) = req.headers().get("x-real-ip").and_then(|v| v.to_str().ok()) {
        let trimmed = xri.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Some(info) = req.extensions().get::<ConnectInfo<std::net::SocketAddr>>() {
        let ip: IpAddr = info.0.ip();
        return ip.to_string();
    }
    "unknown".to_string()
}

pub async fn rate_limit_middleware(
    State(limiter): State<RateLimiter>,
    req: Request,
    next: Next,
) -> Response {
    let key = client_ip_key(&req);
    match limiter.check(&key) {
        Ok(remaining) => {
            let mut resp = next.run(req).await;
            if let Ok(val) = HeaderValue::from_str(&remaining.to_string()) {
                resp.headers_mut().insert("x-ratelimit-remaining", val);
            }
            resp
        }
        Err(retry_after) => {
            let mut resp = (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({
                    "error": "rate_limit_exceeded",
                    "message": "অনেক বেশি অনুরোধ পাঠানো হয়েছে। অনুগ্রহ করে কিছুক্ষণ পর আবার চেষ্টা করুন। (Too many requests. Please try again shortly.)",
                    "retry_after_secs": retry_after
                })),
            )
                .into_response();
            if let Ok(val) = HeaderValue::from_str(&retry_after.to_string()) {
                resp.headers_mut().insert(header::RETRY_AFTER, val);
            }
            resp
        }
    }
}

pub async fn security_headers_middleware(req: Request, next: Next) -> Response {
    let mut resp = next.run(req).await;
    let headers = resp.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=(), interest-cohort=()"),
    );
    headers.insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static("max-age=31536000; includeSubDomains"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; font-src 'self' https://fonts.gstatic.com; img-src 'self' data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
        ),
    );
    resp
}
