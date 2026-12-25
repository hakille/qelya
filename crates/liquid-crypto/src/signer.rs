use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::rngs::OsRng;
use rand::RngCore;
use zeroize::ZeroizeOnDrop;

use crate::challenge::PaymentChallengePayload;
use crate::error::CryptoError;
use crate::lsm::sign_lsm_manifest;

/// Abstraction for hardware-backed or enclave-isolated Ed25519 payment signers
/// (e.g. Apple Secure Enclave, Android StrongBox, or software enclave fallback).
pub trait HardwareSigner: Send + Sync {
    /// Stable identifier of this signing key.
    fn key_id(&self) -> &str;

    /// Hex-encoded 32-byte Ed25519 public key.
    fn public_key_hex(&self) -> String;

    /// Signs a [`PaymentChallengePayload`] using its domain-separated `canonical_digest()`.
    /// Returns a 64-byte hex-encoded Ed25519 signature.
    fn sign_payment_challenge(
        &self,
        payload: &PaymentChallengePayload,
    ) -> Result<String, CryptoError>;
}

/// Software-emulated hardware enclave holding an Ed25519 [`SigningKey`].
/// Secret key material is zeroized automatically when dropped via `ed25519-dalek`'s
/// `zeroize` support.
#[derive(ZeroizeOnDrop)]
pub struct Ed25519SoftwareEnclave {
    #[zeroize(skip)]
    key_id: String,
    signing_key: SigningKey,
}

impl Ed25519SoftwareEnclave {
    /// Generates a fresh random Ed25519 keypair using OS CSPRNG.
    pub fn generate(key_id: impl Into<String>) -> Self {
        let mut csprng = OsRng;
        let signing_key = SigningKey::generate(&mut csprng);
        Self {
            key_id: key_id.into(),
            signing_key,
        }
    }

    /// Constructs a deterministic enclave keypair from a 32-byte secret seed.
    /// Intended for deterministic test suites and reproducible demo environments.
    pub fn from_seed(key_id: impl Into<String>, seed: [u8; 32]) -> Self {
        let signing_key = SigningKey::from_bytes(&seed);
        Self {
            key_id: key_id.into(),
            signing_key,
        }
    }

    /// Returns the raw 32-byte Ed25519 public key.
    pub fn public_key_bytes(&self) -> [u8; 32] {
        self.signing_key.verifying_key().to_bytes()
    }

    /// Signs a Liquid Service Manifest (LSM) with this enclave key.
    pub fn sign_lsm_manifest(&self, manifest_bytes: &[u8]) -> String {
        sign_lsm_manifest(&self.signing_key, manifest_bytes)
    }
}

impl HardwareSigner for Ed25519SoftwareEnclave {
    fn key_id(&self) -> &str {
        &self.key_id
    }

    fn public_key_hex(&self) -> String {
        hex::encode(self.public_key_bytes())
    }

    fn sign_payment_challenge(
        &self,
        payload: &PaymentChallengePayload,
    ) -> Result<String, CryptoError> {
        let digest = payload.canonical_digest();
        let signature: Signature = self.signing_key.sign(&digest);
        Ok(hex::encode(signature.to_bytes()))
    }
}

/// Verifies a client device Ed25519 signature over `payload.canonical_digest()`.
pub fn verify_payment_signature(
    pubkey_hex: &str,
    payload: &PaymentChallengePayload,
    sig_hex: &str,
) -> Result<(), CryptoError> {
    let verifying_key = parse_verifying_key(pubkey_hex)?;
    let signature = parse_signature(sig_hex)?;
    let digest = payload.canonical_digest();
    verifying_key
        .verify(&digest, &signature)
        .map_err(|_| CryptoError::SignatureVerificationFailed)
}

/// Validates that `pubkey_hex` encodes a syntactically valid 32-byte Ed25519 public key.
pub fn validate_public_key_hex(pubkey_hex: &str) -> Result<(), CryptoError> {
    let _ = parse_verifying_key(pubkey_hex)?;
    Ok(())
}

/// Generates a cryptographically secure random hex nonce of `num_bytes` raw bytes
/// (producing `2 * num_bytes` lowercase hex characters).
pub fn generate_nonce_hex(num_bytes: usize) -> String {
    let mut bytes = vec![0u8; num_bytes];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Transactional server Ed25519 attestor that signs issued [`PaymentChallengePayload`]s
/// so clients can verify a `VerifiedPayTrigger` originated from the genuine transactional
/// server rather than an untrusted LLM or intermediary.
#[derive(ZeroizeOnDrop)]
pub struct ServerAttestor {
    #[zeroize(skip)]
    key_id: String,
    signing_key: SigningKey,
}

impl ServerAttestor {
    /// Generates a fresh random server attestation keypair.
    pub fn generate(key_id: impl Into<String>) -> Self {
        let mut csprng = OsRng;
        let signing_key = SigningKey::generate(&mut csprng);
        Self {
            key_id: key_id.into(),
            signing_key,
        }
    }

    /// Constructs a deterministic server attestor from a 32-byte seed.
    pub fn from_seed(key_id: impl Into<String>, seed: [u8; 32]) -> Self {
        let signing_key = SigningKey::from_bytes(&seed);
        Self {
            key_id: key_id.into(),
            signing_key,
        }
    }

    /// Returns the server key identifier.
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// Returns the hex-encoded 32-byte Ed25519 public key of this server attestor.
    pub fn public_key_hex(&self) -> String {
        hex::encode(self.signing_key.verifying_key().to_bytes())
    }

    /// Signs a [`PaymentChallengePayload`] using its server attestation domain-separated digest.
    pub fn attest_challenge(&self, payload: &PaymentChallengePayload) -> String {
        let digest = payload.server_attestation_digest();
        let signature: Signature = self.signing_key.sign(&digest);
        hex::encode(signature.to_bytes())
    }

    /// Verifies a server attestation signature against this attestor's public key.
    pub fn verify_attestation(
        &self,
        payload: &PaymentChallengePayload,
        attestation_hex: &str,
    ) -> Result<(), CryptoError> {
        verify_server_attestation(&self.public_key_hex(), payload, attestation_hex)
    }
}

/// Verifies a server attestation signature over `payload.server_attestation_digest()`
/// using the trusted server's hex-encoded Ed25519 public key.
pub fn verify_server_attestation(
    server_pubkey_hex: &str,
    payload: &PaymentChallengePayload,
    attestation_hex: &str,
) -> Result<(), CryptoError> {
    let verifying_key = parse_verifying_key(server_pubkey_hex)?;
    let signature = parse_signature(attestation_hex)?;
    let digest = payload.server_attestation_digest();
    verifying_key
        .verify(&digest, &signature)
        .map_err(|_| CryptoError::SignatureVerificationFailed)
}

pub(crate) fn parse_verifying_key(pubkey_hex: &str) -> Result<VerifyingKey, CryptoError> {
    let bytes = hex::decode(pubkey_hex).map_err(|e| CryptoError::InvalidHex(e.to_string()))?;
    if bytes.len() != 32 {
        return Err(CryptoError::InvalidKeyLength {
            expected: 32,
            actual: bytes.len(),
        });
    }
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&bytes);
    VerifyingKey::from_bytes(&arr).map_err(|e| CryptoError::InvalidPublicKey(e.to_string()))
}

pub(crate) fn parse_signature(sig_hex: &str) -> Result<Signature, CryptoError> {
    let bytes = hex::decode(sig_hex).map_err(|e| CryptoError::InvalidHex(e.to_string()))?;
    if bytes.len() != 64 {
        return Err(CryptoError::InvalidSignatureLength {
            expected: 64,
            actual: bytes.len(),
        });
    }
    let mut arr = [0u8; 64];
    arr.copy_from_slice(&bytes);
    Ok(Signature::from_bytes(&arr))
}
