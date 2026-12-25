use thiserror::Error;

/// Errors produced by the Liquid Service Manifest (LSM) validator, registry, and Wasmtime sandbox.
#[derive(Debug, Error)]
pub enum SandboxError {
    /// The manifest violates structural or safety invariants.
    #[error("invalid manifest: {0}")]
    InvalidManifest(String),

    /// The manifest signature is missing, malformed, or failed strict Ed25519 verification.
    #[error("invalid manifest signature: {0}")]
    InvalidSignature(String),

    /// WebAssembly Text (WAT) failed to parse into binary Wasm.
    #[error("WAT compilation error: {0}")]
    WatCompilation(String),

    /// Wasmtime failed to validate or compile the WebAssembly module.
    #[error("Wasm module compilation error: {0}")]
    WasmCompilation(String),

    /// Wasmtime failed to instantiate the WebAssembly module.
    #[error("Wasm instantiation error: {0}")]
    Instantiation(String),

    /// The plugin failed to export a required ABI symbol (`memory` or `execute_action`).
    #[error("missing required Wasm export: {0}")]
    MissingExport(String),

    /// No registered service matched the requested `service_id`.
    #[error("service not found: {0}")]
    ServiceNotFound(String),

    /// The service does not declare the requested action name in its LSM manifest.
    #[error("action '{action}' not found on service '{service_id}'")]
    ActionNotFound { service_id: String, action: String },

    /// The plugin exhausted its deterministic Wasmtime fuel budget.
    #[error("fuel exhausted executing '{service_id}::{action}' (budget: {fuel_budget})")]
    FuelExhausted {
        service_id: String,
        action: String,
        fuel_budget: u64,
    },

    /// The plugin exceeded its configured linear memory ceiling.
    #[error(
        "memory limit exceeded executing '{service_id}::{action}' (limit: {max_memory_bytes} bytes)"
    )]
    MemoryLimitExceeded {
        service_id: String,
        action: String,
        max_memory_bytes: usize,
    },

    /// The plugin trapped during execution for a reason other than fuel exhaustion.
    #[error("Wasm trap executing '{service_id}::{action}': {trap}")]
    Trap {
        service_id: String,
        action: String,
        trap: String,
    },

    /// A host/runtime execution failure occurred outside a recognized Wasm trap.
    #[error("sandbox execution failed: {0}")]
    ExecutionFailed(String),

    /// The packed `(ptr << 32) | len` return value pointed outside guest linear memory.
    #[error("invalid output pointer: ptr={ptr}, len={len}, memory_len={memory_len}")]
    InvalidOutputPointer {
        ptr: u32,
        len: u32,
        memory_len: usize,
    },

    /// The guest output buffer was not valid UTF-8.
    #[error("plugin output is not valid UTF-8: {0}")]
    InvalidOutputUtf8(#[from] std::str::Utf8Error),

    /// The guest output buffer was not valid JSON.
    #[error("plugin output is not valid JSON: {0}")]
    InvalidOutputJson(#[from] serde_json::Error),
}
