//! Error types for `liquid-core`.

use lcbp_protocol::LcbpError;
use liquid_crypto::CryptoError;
use liquid_primitives::{AstCodecError, ValidationError};
use thiserror::Error;

/// Unified error type returned by `liquid-core` subsystems.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("cryptographic operation failed: {0}")]
    Crypto(#[from] CryptoError),

    #[error("card validation failed: {0}")]
    Validation(#[from] ValidationError),

    #[error("LCBP protocol error: {0}")]
    Lcbp(#[from] LcbpError),

    #[error("AST codec error: {0}")]
    Ast(#[from] AstCodecError),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("hex decoding error: {0}")]
    Hex(#[from] hex::FromHexError),

    #[cfg(feature = "sqlite")]
    #[error("SQLite storage error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("storage lock poisoned: {0}")]
    LockPoisoned(String),

    #[error("entity not found: {0}")]
    NotFound(String),

    #[error("invalid input: {0}")]
    InvalidInput(String),
}
