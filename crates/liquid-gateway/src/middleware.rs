//! Axum Security Headers & Sliding-Window Per-Client Rate-Limiting Middleware.
//!
//! Attaches hardened HTTP security headers to every response:
//! - `X-Content-Type-Options: nosniff`
//! - `Referrer-Policy: strict-origin-when-cross-origin`
//! - `Permissions-Policy: camera=(), microphone=(self), geolocation=(self), payment=()`
//!
//! Enforces a per-client sliding-window rate limiter on `/api/v1/*` (exempting `/api/v1/health`
//! and `/api/v1/metrics` from quota blocking so probes/Prometheus never trigger 429) and reports
//! `X-RateLimit-Limit` and `X-RateLimit-Remaining` on every response.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::{Request, State};
use axum::http::header::{HeaderName, HeaderValue};
use axum::http::HeaderMap;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::error::GatewayError;
use crate::state::AppState;

static HEADER_X_CONTENT_TYPE_OPTIONS: HeaderName =
    HeaderName::from_static("x-content-type-options");
static HEADER_REFERRER_POLICY: HeaderName = HeaderName::from_static("referrer-policy");
static HEADER_PERMISSIONS_POLICY: HeaderName = HeaderName::from_static("permissions-policy");
static HEADER_RATELIMIT_LIMIT: HeaderName = HeaderName::from_static("x-ratelimit-limit");
static HEADER_RATELIMIT_REMAINING: HeaderName = HeaderName::from_static("x-ratelimit-remaining");
static HEADER_RETRY_AFTER: HeaderName = HeaderName::from_static("retry-after");

/// Decision returned by [`SlidingWindowLimiter::check`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimitDecision {
    pub allowed: bool,
    pub limit: usize,
    pub remaining: usize,
    pub retry_after_secs: u64,
}

/// Sliding-window per-client rate limiter.
pub struct SlidingWindowLimiter {
    max_requests: usize,
    window: Duration,
    hits: HashMap<String, VecDeque<Instant>>,
}

impl SlidingWindowLimiter {
    /// Creates a sliding-window limiter allowing `max_requests` per `window` for each client key.
    #[must_use]
    pub fn new(max_requests: usize, window: Duration) -> Self {
        Self {
            max_requests: max_requests.max(1),
            window: window.max(Duration::from_millis(100)),
            hits: HashMap::new(),
        }
    }

    /// Evaluates whether `key` is permitted now, recording the hit when allowed.
    pub fn check(&mut self, key: &str) -> RateLimitDecision {
        let now = Instant::now();
        let entry = self.hits.entry(key.to_string()).or_default();
        while let Some(&oldest) = entry.front() {
            if now.duration_since(oldest) >= self.window {
                entry.pop_front();
            } else {
                break;
            }
        }

        if entry.len() < self.max_requests {
            entry.push_back(now);
            let remaining = self.max_requests.saturating_sub(entry.len());
            RateLimitDecision {
                allowed: true,
                limit: self.max_requests,
                remaining,
                retry_after_secs: 0,
            }
        } else {
            let retry_after_secs = entry
                .front()
                .map(|oldest| {
                    self.window
                        .saturating_sub(now.duration_since(*oldest))
                        .as_secs()
                        .max(1)
                })
                .unwrap_or(1);
            RateLimitDecision {
                allowed: false,
                limit: self.max_requests,
                remaining: 0,
                retry_after_secs,
            }
        }
    }

    /// Peeks at the remaining quota for `key` without consuming a slot.
    #[must_use]
    pub fn peek(&self, key: &str) -> RateLimitDecision {
        let now = Instant::now();
        let used = self
            .hits
            .get(key)
            .map(|q| {
                q.iter()
                    .filter(|&&ts| now.duration_since(ts) < self.window)
                    .count()
            })
            .unwrap_or(0);
        RateLimitDecision {
            allowed: used < self.max_requests,
            limit: self.max_requests,
            remaining: self.max_requests.saturating_sub(used),
            retry_after_secs: 0,
        }
    }
}

/// Extracts a stable per-client rate-limiting key from incoming HTTP headers.
#[must_use]
pub fn extract_client_rate_key(headers: &HeaderMap) -> String {
    if let Some(val) = headers
        .get("x-forwarded-for")
        .or_else(|| headers.get("x-client-id"))
        .and_then(|v| v.to_str().ok())
    {
        if let Some(first) = val.split(',').next() {
            let trimmed = first.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    "local".to_string()
}

/// Attaches Qelya v0.5.0 security headers and rate-limit headers to an HTTP response.
fn attach_headers(headers: &mut HeaderMap, decision: RateLimitDecision) {
    headers.insert(
        HEADER_X_CONTENT_TYPE_OPTIONS.clone(),
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        HEADER_REFERRER_POLICY.clone(),
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        HEADER_PERMISSIONS_POLICY.clone(),
        HeaderValue::from_static("camera=(), microphone=(self), geolocation=(self), payment=()"),
    );
    if let Ok(limit_val) = HeaderValue::from_str(&decision.limit.to_string()) {
        headers.insert(HEADER_RATELIMIT_LIMIT.clone(), limit_val);
    }
    if let Ok(rem_val) = HeaderValue::from_str(&decision.remaining.to_string()) {
        headers.insert(HEADER_RATELIMIT_REMAINING.clone(), rem_val);
    }
    if !decision.allowed {
        if let Ok(retry_val) = HeaderValue::from_str(&decision.retry_after_secs.to_string()) {
            headers.insert(HEADER_RETRY_AFTER.clone(), retry_val);
        }
    }
}

/// Axum middleware enforcing security headers, request telemetry, and sliding-window rate limiting.
pub async fn security_and_rate_limit_middleware(
    State(state): State<Arc<AppState>>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path().to_string();
    let client_key = extract_client_rate_key(req.headers());
    state.record_http_request();

    let is_probe = path == "/api/v1/health" || path == "/api/v1/metrics";
    let is_api = path.starts_with("/api/v1/");

    let decision = if is_api && !is_probe {
        state.evaluate_rate_limit(&client_key)
    } else {
        state.peek_rate_limit(&client_key)
    };

    if is_api && !is_probe && !decision.allowed {
        let mut resp = GatewayError::RateLimited(format!(
            "too many requests for client '{client_key}'"
        ))
        .into_response();
        attach_headers(resp.headers_mut(), decision);
        return resp;
    }

    let mut resp = next.run(req).await;
    attach_headers(resp.headers_mut(), decision);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliding_window_limiter_enforces_quota_and_recovers_after_window() {
        let mut limiter = SlidingWindowLimiter::new(2, Duration::from_millis(120));
        let d1 = limiter.check("client-a");
        assert!(d1.allowed);
        assert_eq!(d1.remaining, 1);

        let d2 = limiter.check("client-a");
        assert!(d2.allowed);
        assert_eq!(d2.remaining, 0);

        let d3 = limiter.check("client-a");
        assert!(!d3.allowed);
        assert_eq!(d3.remaining, 0);
        assert!(d3.retry_after_secs >= 1);

        // Separate client has independent quota
        let b1 = limiter.check("client-b");
        assert!(b1.allowed);
        assert_eq!(b1.remaining, 1);

        // After sliding window expires, client-a recovers full quota
        std::thread::sleep(Duration::from_millis(140));
        let d4 = limiter.check("client-a");
        assert!(d4.allowed);
        assert_eq!(d4.remaining, 1);
    }
}
