use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::SandboxError;

const MANIFEST_DOMAIN_TAG: &[u8] = b"LIQUID-LSM-V1\0";

/// Declaration of a single invocable action exposed by a Liquid Service Manifest (LSM) plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LsmActionSpec {
    pub name: String,
    pub description: String,
    pub input_schema_hint: String,
}

/// Liquid Service Manifest (LSM v1) describing a geo-scoped, capability-bounded Wasm plugin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiquidServiceManifest {
    pub service_id: String,
    pub name: String,
    pub category: String,
    pub city: String,
    pub lat: f64,
    pub lng: f64,
    pub radius_meters: u32,
    pub actions: Vec<LsmActionSpec>,
    pub checkout_endpoint: String,
    pub allowed_hosts: Vec<String>,
    pub max_fuel: u64,
    pub max_memory_bytes: usize,
    pub publisher_pubkey_hex: String,
    pub signature_hex: String,
}

impl LiquidServiceManifest {
    /// Returns the 1-based Wasm ABI `action_id` corresponding to `action_name`.
    pub fn action_id(&self, action_name: &str) -> Option<i32> {
        self.actions
            .iter()
            .position(|spec| spec.name == action_name)
            .and_then(|idx| i32::try_from(idx + 1).ok())
    }

    /// Validates structural invariants unrelated to the cryptographic signature.
    pub fn validate_structure(&self) -> Result<(), SandboxError> {
        if self.service_id.trim().is_empty() {
            return Err(SandboxError::InvalidManifest(
                "service_id must not be empty".to_string(),
            ));
        }
        if self.name.trim().is_empty() {
            return Err(SandboxError::InvalidManifest(
                "name must not be empty".to_string(),
            ));
        }
        if self.category.trim().is_empty() {
            return Err(SandboxError::InvalidManifest(
                "category must not be empty".to_string(),
            ));
        }
        if !self.lat.is_finite() || !(-90.0..=90.0).contains(&self.lat) {
            return Err(SandboxError::InvalidManifest(format!(
                "invalid latitude: {}",
                self.lat
            )));
        }
        if !self.lng.is_finite() || !(-180.0..=180.0).contains(&self.lng) {
            return Err(SandboxError::InvalidManifest(format!(
                "invalid longitude: {}",
                self.lng
            )));
        }
        if self.actions.is_empty() {
            return Err(SandboxError::InvalidManifest(
                "manifest must declare at least one action".to_string(),
            ));
        }
        for (idx, action) in self.actions.iter().enumerate() {
            if action.name.trim().is_empty() {
                return Err(SandboxError::InvalidManifest(format!(
                    "action at index {idx} has an empty name"
                )));
            }
            if self.actions[..idx].iter().any(|a| a.name == action.name) {
                return Err(SandboxError::InvalidManifest(format!(
                    "duplicate action name '{}'",
                    action.name
                )));
            }
        }
        if self.max_fuel == 0 {
            return Err(SandboxError::InvalidManifest(
                "max_fuel must be greater than zero".to_string(),
            ));
        }
        if self.max_memory_bytes == 0 {
            return Err(SandboxError::InvalidManifest(
                "max_memory_bytes must be greater than zero".to_string(),
            ));
        }
        Ok(())
    }
}

/// Generates a fresh Ed25519 publisher signing key using OS randomness.
pub fn generate_publisher_keypair() -> SigningKey {
    SigningKey::generate(&mut OsRng)
}

/// Computes the canonical SHA-256 digest over all immutable fields of a [`LiquidServiceManifest`].
///
/// The canonical encoding uses a fixed domain separator (`LIQUID-LSM-V1\0`) and explicit
/// length-prefixed framing for every string and vector field, plus IEEE-754 big-endian bit
/// patterns for `lat` and `lng`, excluding only `signature_hex`.
pub fn canonical_manifest_digest(manifest: &LiquidServiceManifest) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(MANIFEST_DOMAIN_TAG);

    update_str(&mut hasher, &manifest.service_id);
    update_str(&mut hasher, &manifest.name);
    update_str(&mut hasher, &manifest.category);
    update_str(&mut hasher, &manifest.city);
    hasher.update(manifest.lat.to_bits().to_be_bytes());
    hasher.update(manifest.lng.to_bits().to_be_bytes());
    hasher.update(manifest.radius_meters.to_be_bytes());

    update_len(&mut hasher, manifest.actions.len());
    for action in &manifest.actions {
        update_str(&mut hasher, &action.name);
        update_str(&mut hasher, &action.description);
        update_str(&mut hasher, &action.input_schema_hint);
    }

    update_str(&mut hasher, &manifest.checkout_endpoint);

    update_len(&mut hasher, manifest.allowed_hosts.len());
    for host in &manifest.allowed_hosts {
        update_str(&mut hasher, host);
    }

    hasher.update(manifest.max_fuel.to_be_bytes());
    hasher.update((manifest.max_memory_bytes as u64).to_be_bytes());
    update_str(&mut hasher, &manifest.publisher_pubkey_hex);

    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

/// Signs a [`LiquidServiceManifest`] in place with an Ed25519 [`SigningKey`].
///
/// Populates `publisher_pubkey_hex` from `signing_key` first so the publisher identity is
/// cryptographically bound into the canonical manifest digest, then writes `signature_hex`.
pub fn sign_manifest(manifest: &mut LiquidServiceManifest, signing_key: &SigningKey) {
    let verifying_key = signing_key.verifying_key();
    manifest.publisher_pubkey_hex = hex::encode(verifying_key.to_bytes());
    let digest = canonical_manifest_digest(manifest);
    let signature = signing_key.sign(&digest);
    manifest.signature_hex = hex::encode(signature.to_bytes());
}

/// Strictly verifies both the structural invariants and Ed25519 signature of a manifest.
///
/// Uses [`VerifyingKey::verify_strict`] to reject malleable or small-order Ed25519 signatures.
pub fn verify_manifest(manifest: &LiquidServiceManifest) -> Result<(), SandboxError> {
    manifest.validate_structure()?;

    if manifest.publisher_pubkey_hex.trim().is_empty() {
        return Err(SandboxError::InvalidSignature(
            "missing publisher_pubkey_hex".to_string(),
        ));
    }
    if manifest.signature_hex.trim().is_empty() {
        return Err(SandboxError::InvalidSignature(
            "missing signature_hex".to_string(),
        ));
    }

    let pubkey_bytes = hex::decode(&manifest.publisher_pubkey_hex).map_err(|err| {
        SandboxError::InvalidSignature(format!("invalid publisher_pubkey_hex: {err}"))
    })?;
    let pubkey_array: [u8; 32] = pubkey_bytes.try_into().map_err(|_| {
        SandboxError::InvalidSignature("publisher public key must be exactly 32 bytes".to_string())
    })?;
    let verifying_key = VerifyingKey::from_bytes(&pubkey_array).map_err(|err| {
        SandboxError::InvalidSignature(format!("invalid Ed25519 public key: {err}"))
    })?;

    let sig_bytes = hex::decode(&manifest.signature_hex)
        .map_err(|err| SandboxError::InvalidSignature(format!("invalid signature_hex: {err}")))?;
    let sig_array: [u8; 64] = sig_bytes.try_into().map_err(|_| {
        SandboxError::InvalidSignature("Ed25519 signature must be exactly 64 bytes".to_string())
    })?;
    let signature = Signature::from_bytes(&sig_array);

    let digest = canonical_manifest_digest(manifest);
    verifying_key
        .verify_strict(&digest, &signature)
        .map_err(|err| {
            SandboxError::InvalidSignature(format!(
                "Ed25519 signature verification failed for '{}': {err}",
                manifest.service_id
            ))
        })
}

fn update_len(hasher: &mut Sha256, len: usize) {
    hasher.update((len as u64).to_be_bytes());
}

fn update_str(hasher: &mut Sha256, value: &str) {
    update_len(hasher, value.len());
    hasher.update(value.as_bytes());
}
