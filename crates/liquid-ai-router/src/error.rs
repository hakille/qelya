//! Error types for `liquid-ai-router`.

use lcbp_protocol::LcbpError;
use liquid_core::CoreError;
use liquid_ledger::LedgerError;
use liquid_mcp::McpError;
use liquid_primitives::{AstCodecError, CardFrameError, ValidationError};
use liquid_proactive::ProactiveError;
use liquid_wasm_sandbox::SandboxError;
use thiserror::Error;

/// Unified error type returned by the 3-Tier AI Router and Vision streaming pipeline.
#[derive(Debug, Error)]
pub enum RouterError {
    #[error("core runtime error: {0}")]
    Core(#[from] CoreError),

    #[error("ledger error: {0}")]
    Ledger(#[from] LedgerError),

    #[error("Wasmtime LSM sandbox error: {0}")]
    Sandbox(#[from] SandboxError),

    #[error("MCP connector error: {0}")]
    Mcp(#[from] McpError),

    #[error("proactive sentinel error: {0}")]
    Proactive(#[from] ProactiveError),

    #[error("LCBP protocol error: {0}")]
    Lcbp(#[from] LcbpError),

    #[error("card validation error: {0}")]
    Validation(#[from] ValidationError),

    #[error("AST codec error: {0}")]
    Ast(#[from] AstCodecError),

    #[error("card framing error: {0}")]
    CardFrame(#[from] CardFrameError),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("external LLM provider error: {0}")]
    ExternalProvider(String),

    #[error("invalid router input: {0}")]
    InvalidInput(String),
}
