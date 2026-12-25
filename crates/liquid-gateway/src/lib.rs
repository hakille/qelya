//! Dual-Stack Edge Gateway (`liquid-gateway`) for Liquid Cards OS.
//!
//! Exposes:
//! 1. **Native QUIC/LCBP v0.1 Server** (`quinn` + `rustls` + `rcgen`) streaming authenticated
//!    ChaCha20-Poly1305 binary LCBP frames.
//! 2. **Axum HTTP REST + Binary WebSocket (`/ws/lcbp`) Server** powering the Liquid Cards OS
//!    web and mobile clients with 100% schema-aligned DTOs, zero-trust Ed25519 payment
//!    execution, Wasmtime LSM sandboxing, and double-entry ledger inspection.

pub mod dto;
pub mod error;
pub mod http;
pub mod quic;
pub mod state;
pub mod ws;

pub use dto::*;
pub use error::GatewayError;
pub use http::build_http_router;
pub use quic::{quic_exchange_frames, spawn_quic_server, QuicServerHandle, LCBP_QUIC_ALPN};
pub use state::{
    resolve_default_static_dir, AppState, GatewayConfig, SharedCardRecord, StoredChallenge,
};
