//! Capability-based Wasmtime sandbox and Ed25519-signed Liquid Service Manifest (LSM v1) runtime
//! for Liquid Cards OS.

pub mod error;
pub mod manifest;
pub mod plugins;
pub mod registry;
pub mod runtime;

pub use error::SandboxError;
pub use manifest::{
    canonical_manifest_digest, generate_publisher_keypair, sign_manifest, verify_manifest,
    LiquidServiceManifest, LsmActionSpec,
};
pub use plugins::{
    default_signed_plugins, EmbeddedPluginBundle, BISTRO_PARIS_WAT, DEFAULT_PLUGIN_MAX_FUEL,
    DEFAULT_PLUGIN_MAX_MEMORY_BYTES, RETAIL_COMPARATOR_WAT, SERVICE_BISTRO_PARIS,
    SERVICE_RETAIL_ORACLE, SERVICE_TRANSIT_PARIS, TRANSIT_MOBILITY_WAT,
};
pub use registry::{haversine_distance_meters, LsmRegistry, NearbyService};
pub use runtime::{PluginExecutionResult, WasmSandbox};
