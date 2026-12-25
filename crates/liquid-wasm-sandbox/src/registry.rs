use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use wasmtime::Module;

use crate::error::SandboxError;
use crate::manifest::{verify_manifest, LiquidServiceManifest};
use crate::plugins::default_signed_plugins;
use crate::runtime::{PluginExecutionResult, WasmSandbox};

const EARTH_RADIUS_METERS: f64 = 6_371_000.0;

/// Result item returned by [`LsmRegistry::discover_nearby`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NearbyService {
    pub manifest: LiquidServiceManifest,
    pub distance_meters: f64,
}

struct RegisteredService {
    manifest: LiquidServiceManifest,
    module: Module,
}

/// Geo-spatial registry of Ed25519-verified Liquid Service Manifests and pre-compiled Wasm modules.
pub struct LsmRegistry {
    sandbox: WasmSandbox,
    services: BTreeMap<String, RegisteredService>,
}

impl LsmRegistry {
    /// Creates an empty [`LsmRegistry`] backed by a fresh fuel-metered [`WasmSandbox`].
    pub fn new() -> Result<Self, SandboxError> {
        Ok(Self {
            sandbox: WasmSandbox::new()?,
            services: BTreeMap::new(),
        })
    }

    /// Creates an [`LsmRegistry`] pre-populated with the 3 default Ed25519-signed ecosystem
    /// WebAssembly services (`bistro_paris`, `transit_mobility`, and `retail_comparator`).
    pub fn with_default_ecosystem() -> Result<Self, SandboxError> {
        let mut registry = Self::new()?;
        for bundle in default_signed_plugins() {
            registry.register_signed_service_wat(bundle.manifest, bundle.wat_source)?;
        }
        Ok(registry)
    }

    /// Verifies the manifest's Ed25519 signature strictly, compiles the Wasm binary module,
    /// and registers the service.
    ///
    /// Any manifest with a missing, malformed, or tampered signature is rejected prior to
    /// compiling or storing the Wasm module.
    pub fn register_signed_service(
        &mut self,
        manifest: LiquidServiceManifest,
        wasm_bytes: &[u8],
    ) -> Result<(), SandboxError> {
        verify_manifest(&manifest)?;
        let module = self.sandbox.compile_wasm(wasm_bytes)?;
        let service_id = manifest.service_id.clone();
        self.services
            .insert(service_id, RegisteredService { manifest, module });
        Ok(())
    }

    /// Verifies the manifest's Ed25519 signature strictly, parses the WAT source to Wasm,
    /// compiles it, and registers the service.
    pub fn register_signed_service_wat(
        &mut self,
        manifest: LiquidServiceManifest,
        wat_source: &str,
    ) -> Result<(), SandboxError> {
        verify_manifest(&manifest)?;
        let wasm_bytes =
            wat::parse_str(wat_source).map_err(|err| SandboxError::WatCompilation(err.to_string()))?;
        self.register_signed_service(manifest, &wasm_bytes)
    }

    /// Discovers registered services whose geo-fence covers `(lat, lng)` using the Haversine
    /// great-circle distance formula, optionally filtered by `category_filter`.
    ///
    /// Results are sorted by ascending `distance_meters` (tie-broken by `service_id`).
    pub fn discover_nearby(
        &self,
        lat: f64,
        lng: f64,
        category_filter: Option<&str>,
    ) -> Vec<NearbyService> {
        let mut matches: Vec<NearbyService> = self
            .services
            .values()
            .filter_map(|entry| {
                if let Some(filter) = category_filter {
                    if !entry.manifest.category.eq_ignore_ascii_case(filter) {
                        return None;
                    }
                }
                let distance_meters =
                    haversine_distance_meters(lat, lng, entry.manifest.lat, entry.manifest.lng);
                if distance_meters <= f64::from(entry.manifest.radius_meters) {
                    Some(NearbyService {
                        manifest: entry.manifest.clone(),
                        distance_meters,
                    })
                } else {
                    None
                }
            })
            .collect();

        matches.sort_by(|a, b| {
            a.distance_meters
                .total_cmp(&b.distance_meters)
                .then_with(|| a.manifest.service_id.cmp(&b.manifest.service_id))
        });

        matches
    }

    /// Invokes a named action on a registered service inside an isolated Wasmtime sandbox.
    pub fn invoke(
        &self,
        service_id: &str,
        action_name: &str,
        param: i32,
    ) -> Result<PluginExecutionResult, SandboxError> {
        let entry = self
            .services
            .get(service_id)
            .ok_or_else(|| SandboxError::ServiceNotFound(service_id.to_string()))?;

        let action_id =
            entry
                .manifest
                .action_id(action_name)
                .ok_or_else(|| SandboxError::ActionNotFound {
                    service_id: service_id.to_string(),
                    action: action_name.to_string(),
                })?;

        self.sandbox
            .execute(&entry.manifest, &entry.module, action_name, action_id, param)
    }

    /// Returns the registered manifest for `service_id`, if present.
    pub fn get_manifest(&self, service_id: &str) -> Option<&LiquidServiceManifest> {
        self.services.get(service_id).map(|entry| &entry.manifest)
    }

    /// Lists all registered manifests in deterministic `service_id` order.
    pub fn list_manifests(&self) -> Vec<&LiquidServiceManifest> {
        self.services
            .values()
            .map(|entry| &entry.manifest)
            .collect()
    }

    /// Returns the number of registered services.
    pub fn len(&self) -> usize {
        self.services.len()
    }

    /// Returns `true` if no services are registered.
    pub fn is_empty(&self) -> bool {
        self.services.is_empty()
    }

    /// Returns a reference to the underlying [`WasmSandbox`].
    pub fn sandbox(&self) -> &WasmSandbox {
        &self.sandbox
    }
}

/// Computes the Haversine great-circle distance in meters between two WGS-84 coordinates.
pub fn haversine_distance_meters(lat1: f64, lng1: f64, lat2: f64, lng2: f64) -> f64 {
    let lat1_rad = lat1.to_radians();
    let lat2_rad = lat2.to_radians();
    let dlat = (lat2 - lat1).to_radians();
    let dlng = (lng2 - lng1).to_radians();

    let sin_dlat = (dlat * 0.5).sin();
    let sin_dlng = (dlng * 0.5).sin();

    let a = sin_dlat * sin_dlat + lat1_rad.cos() * lat2_rad.cos() * sin_dlng * sin_dlng;
    let c = 2.0 * a.clamp(0.0, 1.0).sqrt().asin();
    EARTH_RADIUS_METERS * c
}
