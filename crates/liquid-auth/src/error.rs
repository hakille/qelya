//! Error types for `liquid-auth`.

use thiserror::Error;

/// Comprehensive error enumeration covering validation, cryptographic verification,
/// WebAuthn Passkey replay checks, RFC 9700 refresh token reuse detection, and storage.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AuthError {
    #[error("invalid email address: {0}")]
    InvalidEmail(String),

    #[error("weak password: {0}")]
    WeakPassword(String),

    #[error("an account with email '{0}' already exists")]
    EmailAlreadyExists(String),

    #[error("invalid email or password")]
    InvalidCredentials,

    #[error("unsupported data residency region '{0}'")]
    InvalidRegion(String),

    #[error("invalid ISO-4217 currency code '{0}'")]
    InvalidCurrency(String),

    #[error("user not found: {0}")]
    UserNotFound(String),

    #[error("session not found: {0}")]
    SessionNotFound(String),

    #[error("session has been revoked")]
    SessionRevoked,

    #[error("passkey not found: {0}")]
    PasskeyNotFound(String),

    #[error("passkey challenge not found or already consumed: {0}")]
    ChallengeNotFound(String),

    #[error("passkey challenge has expired")]
    ChallengeExpired,

    #[error("passkey sign_count replay detected (stored={stored}, received={received}); potential cloned authenticator")]
    PasskeySignCountReplay { stored: u32, received: u32 },

    #[error("invalid token: {0}")]
    InvalidToken(String),

    #[error("token has expired")]
    TokenExpired,

    #[error("refresh token reuse detected (RFC 9700); revoked entire family '{family_id}' and session '{session_id}'")]
    TokenReuseDetected {
        family_id: String,
        session_id: String,
    },

    #[error("password hashing failure: {0}")]
    PasswordHashError(String),

    #[error("storage backend error: {0}")]
    StorageError(String),

    #[error("PostgreSQL configuration or schema verification error: {0}")]
    DatabaseConfigError(String),
}
