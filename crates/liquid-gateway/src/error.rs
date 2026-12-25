use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use thiserror::Error;

/// Unified error type returned by `liquid-gateway` REST, WebSocket, and QUIC handlers.
#[derive(Debug, Error)]
pub enum GatewayError {
    #[error("bad request: {0}")]
    BadRequest(String),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("conflict: {0}")]
    Conflict(String),

    #[error("rate limit exceeded: {0}")]
    RateLimited(String),

    #[error("ledger error: {0}")]
    Ledger(#[from] liquid_ledger::LedgerError),

    #[error("router error: {0}")]
    Router(#[from] liquid_ai_router::RouterError),

    #[error("core error: {0}")]
    Core(#[from] liquid_core::CoreError),

    #[error("crypto error: {0}")]
    Crypto(#[from] liquid_crypto::CryptoError),

    #[error("protocol error: {0}")]
    Protocol(#[from] lcbp_protocol::LcbpError),

    #[error("validation error: {0}")]
    Validation(#[from] liquid_primitives::ValidationError),

    #[error("sandbox error: {0}")]
    Sandbox(#[from] liquid_wasm_sandbox::SandboxError),

    #[error("authentication error: {0}")]
    Auth(#[from] liquid_auth::AuthError),

    #[error("MCP connector error: {0}")]
    Mcp(#[from] liquid_mcp::McpError),

    #[error("proactive autonomy error: {0}")]
    Proactive(#[from] liquid_proactive::ProactiveError),

    #[error("transport error: {0}")]
    Transport(String),

    #[error("internal error: {0}")]
    Internal(String),
}

#[derive(Debug, Serialize)]
struct ErrorEnvelope {
    code: &'static str,
    error: String,
}

impl GatewayError {
    #[must_use]
    pub fn status_and_code(&self) -> (StatusCode, &'static str) {
        match self {
            Self::BadRequest(_) | Self::Validation(_) => (StatusCode::BAD_REQUEST, "BAD_REQUEST"),
            Self::NotFound(_) => (StatusCode::NOT_FOUND, "NOT_FOUND"),
            Self::Conflict(_) => (StatusCode::CONFLICT, "CONFLICT"),
            Self::RateLimited(_) => (StatusCode::TOO_MANY_REQUESTS, "RATE_LIMITED"),
            Self::Core(liquid_core::CoreError::NotFound(_)) => {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            }
            Self::Auth(err) => match err {
                liquid_auth::AuthError::InvalidCredentials
                | liquid_auth::AuthError::InvalidToken(_)
                | liquid_auth::AuthError::TokenExpired
                | liquid_auth::AuthError::SessionRevoked
                | liquid_auth::AuthError::TokenReuseDetected { .. }
                | liquid_auth::AuthError::PasskeySignCountReplay { .. } => {
                    (StatusCode::UNAUTHORIZED, "AUTH_UNAUTHORIZED")
                }
                liquid_auth::AuthError::EmailAlreadyExists(_) => {
                    (StatusCode::CONFLICT, "EMAIL_ALREADY_EXISTS")
                }
                liquid_auth::AuthError::UserNotFound(_)
                | liquid_auth::AuthError::SessionNotFound(_)
                | liquid_auth::AuthError::PasskeyNotFound(_)
                | liquid_auth::AuthError::ChallengeNotFound(_) => {
                    (StatusCode::NOT_FOUND, "AUTH_NOT_FOUND")
                }
                liquid_auth::AuthError::ChallengeExpired => {
                    (StatusCode::GONE, "CHALLENGE_EXPIRED")
                }
                liquid_auth::AuthError::InvalidRegion(_)
                | liquid_auth::AuthError::InvalidCurrency(_)
                | liquid_auth::AuthError::InvalidEmail(_)
                | liquid_auth::AuthError::WeakPassword(_) => {
                    (StatusCode::BAD_REQUEST, "INVALID_AUTH_INPUT")
                }
                _ => (StatusCode::INTERNAL_SERVER_ERROR, "AUTH_ERROR"),
            },
            Self::Mcp(err) => match err {
                liquid_mcp::McpError::ServerNotFound(_)
                | liquid_mcp::McpError::ToolNotFound { .. } => {
                    (StatusCode::NOT_FOUND, "MCP_NOT_FOUND")
                }
                liquid_mcp::McpError::ServerDisconnected(_) => {
                    (StatusCode::CONFLICT, "MCP_DISCONNECTED")
                }
                liquid_mcp::McpError::InvalidServerSpec(_)
                | liquid_mcp::McpError::DuplicateServerId(_) => {
                    (StatusCode::BAD_REQUEST, "MCP_INVALID_REQUEST")
                }
                _ => (StatusCode::INTERNAL_SERVER_ERROR, "MCP_ERROR"),
            },
            Self::Proactive(err) => match err {
                liquid_proactive::ProactiveError::PulseNotFound(_)
                | liquid_proactive::ProactiveError::RoutineNotFound(_)
                | liquid_proactive::ProactiveError::PermissionNotFound(_)
                | liquid_proactive::ProactiveError::AuditEntryNotFound(_) => {
                    (StatusCode::NOT_FOUND, "PROACTIVE_NOT_FOUND")
                }
                liquid_proactive::ProactiveError::PermissionAlreadyResolved(_)
                | liquid_proactive::ProactiveError::AuditAlreadyRolledBack(_) => {
                    (StatusCode::CONFLICT, "PROACTIVE_CONFLICT")
                }
                liquid_proactive::ProactiveError::AuditActionNotReversible(_) => {
                    (StatusCode::BAD_REQUEST, "AUDIT_NOT_REVERSIBLE")
                }
                liquid_proactive::ProactiveError::InvalidRoutineInput(_) => {
                    (StatusCode::BAD_REQUEST, "PROACTIVE_INVALID_REQUEST")
                }
                liquid_proactive::ProactiveError::CardValidation(_) => {
                    (StatusCode::INTERNAL_SERVER_ERROR, "PROACTIVE_CARD_INVALID")
                }
            },
            Self::Ledger(err) => match err {
                liquid_ledger::LedgerError::ChallengeNotFound(_)
                | liquid_ledger::LedgerError::SubscriptionNotFound(_)
                | liquid_ledger::LedgerError::VirtualCardNotFound(_) => {
                    (StatusCode::NOT_FOUND, "NOT_FOUND")
                }
                liquid_ledger::LedgerError::ChallengeExpired { .. }
                | liquid_ledger::LedgerError::ChallengeAlreadyConsumed(_)
                | liquid_ledger::LedgerError::InsufficientFunds { .. } => {
                    (StatusCode::CONFLICT, "LEDGER_CONFLICT")
                }
                liquid_ledger::LedgerError::UnregisteredDeviceKey { .. }
                | liquid_ledger::LedgerError::Crypto(_) => {
                    (StatusCode::UNAUTHORIZED, "SIGNATURE_INVALID")
                }
                liquid_ledger::LedgerError::InvalidAmount(_)
                | liquid_ledger::LedgerError::InvalidCurrency(_)
                | liquid_ledger::LedgerError::InvalidInput(_) => {
                    (StatusCode::BAD_REQUEST, "INVALID_LEDGER_INPUT")
                }
                _ => (StatusCode::INTERNAL_SERVER_ERROR, "LEDGER_ERROR"),
            },
            Self::Crypto(_) => (StatusCode::UNAUTHORIZED, "CRYPTO_ERROR"),
            Self::Protocol(_) => (StatusCode::BAD_REQUEST, "PROTOCOL_ERROR"),
            Self::Router(liquid_ai_router::RouterError::Mcp(err)) => match err {
                liquid_mcp::McpError::ServerNotFound(_)
                | liquid_mcp::McpError::ToolNotFound { .. } => {
                    (StatusCode::NOT_FOUND, "MCP_NOT_FOUND")
                }
                liquid_mcp::McpError::ServerDisconnected(_) => {
                    (StatusCode::CONFLICT, "MCP_DISCONNECTED")
                }
                liquid_mcp::McpError::InvalidServerSpec(_)
                | liquid_mcp::McpError::DuplicateServerId(_) => {
                    (StatusCode::BAD_REQUEST, "MCP_INVALID_REQUEST")
                }
                _ => (StatusCode::INTERNAL_SERVER_ERROR, "MCP_ERROR"),
            },
            Self::Router(liquid_ai_router::RouterError::InvalidInput(_)) => {
                (StatusCode::BAD_REQUEST, "BAD_REQUEST")
            }
            Self::Router(_) | Self::Sandbox(_) | Self::Core(_) | Self::Transport(_) | Self::Internal(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR")
            }
        }
    }
}

impl IntoResponse for GatewayError {
    fn into_response(self) -> Response {
        let (status, code) = self.status_and_code();
        let body = ErrorEnvelope {
            code,
            error: self.to_string(),
        };
        (status, Json(body)).into_response()
    }
}
