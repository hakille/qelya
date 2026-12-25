use ed25519_dalek::{Signature, Signer, SigningKey, Verifier};
use sha2::{Digest, Sha256};

use crate::error::CryptoError;
use crate::signer::{parse_signature, parse_verifying_key};

/// Domain separator for Liquid Service Manifest (LSM) signatures.
pub const LSM_DOMAIN_SEPARATOR: &[u8] = b"LIQUID_SERVICE_MANIFEST_V1";

/// Computes the domain-separated SHA-256 digest of a Liquid Service Manifest:
/// `SHA256("LIQUID_SERVICE_MANIFEST_V1" || 0x00 || manifest_bytes)`.
pub fn lsm_canonical_digest(manifest_bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(LSM_DOMAIN_SEPARATOR);
    hasher.update([0x00]);
    hasher.update(manifest_bytes);
    hasher.finalize().into()
}

/// Signs raw Liquid Service Manifest bytes with an Ed25519 [`SigningKey`] using
/// the `"LIQUID_SERVICE_MANIFEST_V1"` domain separator.
/// Returns a 64-byte lowercase hex-encoded Ed25519 signature.
pub fn sign_lsm_manifest(signing_key: &SigningKey, manifest_bytes: &[u8]) -> String {
    let digest = lsm_canonical_digest(manifest_bytes);
    let signature: Signature = signing_key.sign(&digest);
    hex::encode(signature.to_bytes())
}

/// Verifies an Ed25519 signature over Liquid Service Manifest bytes using the
/// `"LIQUID_SERVICE_MANIFEST_V1"` domain separator.
pub fn verify_lsm_signature(
    pubkey_hex: &str,
    manifest_bytes: &[u8],
    sig_hex: &str,
) -> Result<(), CryptoError> {
    let verifying_key = parse_verifying_key(pubkey_hex)?;
    let signature = parse_signature(sig_hex)?;
    let digest = lsm_canonical_digest(manifest_bytes);
    verifying_key
        .verify(&digest, &signature)
        .map_err(|_| CryptoError::SignatureVerificationFailed)
}
