//! Zero-trust cryptographic foundation for Liquid Cards OS.
//!
//! Provides:
//! - Deterministic canonical encoding & domain-separated digests for [`PaymentChallengePayload`]
//! - [`HardwareSigner`] trait & [`Ed25519SoftwareEnclave`] (zeroized on drop)
//! - [`verify_payment_signature`] for zero-trust transaction authorization
//! - [`ServerAttestor`] & [`verify_server_attestation`] for server-origin proof of `VerifiedPayTrigger`
//! - [`ContextCipher`] (HKDF-SHA256 + ChaCha20-Poly1305 AEAD) for encrypted local memory & cloud E2EE
//! - [`sign_lsm_manifest`] & [`verify_lsm_signature`] for signed Liquid Service Manifests

pub mod challenge;
pub mod context;
pub mod error;
pub mod lsm;
pub mod signer;

pub use challenge::{
    PaymentChallengePayload, SERVER_ATTESTATION_DOMAIN_SEPARATOR, TX_DOMAIN_SEPARATOR,
};
pub use context::{ContextCipher, EncryptedContextBlob};
pub use error::CryptoError;
pub use ed25519_dalek::SigningKey;
pub use lsm::{lsm_canonical_digest, sign_lsm_manifest, verify_lsm_signature, LSM_DOMAIN_SEPARATOR};
pub use signer::{
    generate_nonce_hex, validate_public_key_hex, verify_payment_signature,
    verify_server_attestation, Ed25519SoftwareEnclave, HardwareSigner, ServerAttestor,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_payload() -> PaymentChallengePayload {
        PaymentChallengePayload {
            challenge_id: "chg_0194f001".to_string(),
            amount_minor: 4250,
            currency: "EUR".to_string(),
            merchant_id: "mrc_sncf".to_string(),
            nonce_hex: "00112233445566778899aabbccddeeff".to_string(),
            expires_at_epoch: 1_800_000_000,
        }
    }

    #[test]
    fn canonical_digest_is_deterministic_and_collision_free() {
        let p1 = sample_payload();
        let p2 = sample_payload();
        assert_eq!(p1.canonical_bytes(), p2.canonical_bytes());
        assert_eq!(p1.canonical_digest(), p2.canonical_digest());

        // Length-prefixing prevents boundary-shift collisions across adjacent strings.
        let a = PaymentChallengePayload {
            challenge_id: "ab".to_string(),
            amount_minor: 100,
            currency: "EUR".to_string(),
            merchant_id: "cd".to_string(),
            nonce_hex: "ef".to_string(),
            expires_at_epoch: 10,
        };
        let b = PaymentChallengePayload {
            challenge_id: "a".to_string(),
            amount_minor: 100,
            currency: "EUR".to_string(),
            merchant_id: "bcd".to_string(),
            nonce_hex: "ef".to_string(),
            expires_at_epoch: 10,
        };
        assert_ne!(a.canonical_bytes(), b.canonical_bytes());
        assert_ne!(a.canonical_digest(), b.canonical_digest());
        // Domain separation between tx signing and server attestation.
        assert_ne!(p1.canonical_digest(), p1.server_attestation_digest());
    }

    #[test]
    fn ed25519_enclave_sign_and_verify_payment_challenge() {
        let enclave = Ed25519SoftwareEnclave::from_seed("dev-enclave-1", [0x42; 32]);
        assert_eq!(enclave.key_id(), "dev-enclave-1");

        let payload = sample_payload();
        let sig_hex = enclave.sign_payment_challenge(&payload).unwrap();
        let pubkey_hex = enclave.public_key_hex();

        assert!(verify_payment_signature(&pubkey_hex, &payload, &sig_hex).is_ok());

        // Deterministic seed produces identical key and signature.
        let enclave_dup = Ed25519SoftwareEnclave::from_seed("dev-enclave-1", [0x42; 32]);
        assert_eq!(enclave_dup.public_key_hex(), pubkey_hex);
        assert_eq!(enclave_dup.sign_payment_challenge(&payload).unwrap(), sig_hex);
    }

    #[test]
    fn tamper_rejection_on_amount_merchant_nonce_expiry_and_currency() {
        let enclave = Ed25519SoftwareEnclave::generate("dev-enclave-rand");
        let payload = sample_payload();
        let sig_hex = enclave.sign_payment_challenge(&payload).unwrap();
        let pubkey_hex = enclave.public_key_hex();

        // Tamper amount
        let mut tampered = payload.clone();
        tampered.amount_minor = 4251;
        assert_eq!(
            verify_payment_signature(&pubkey_hex, &tampered, &sig_hex),
            Err(CryptoError::SignatureVerificationFailed)
        );

        // Tamper merchant
        let mut tampered = payload.clone();
        tampered.merchant_id = "mrc_evil".to_string();
        assert_eq!(
            verify_payment_signature(&pubkey_hex, &tampered, &sig_hex),
            Err(CryptoError::SignatureVerificationFailed)
        );

        // Tamper nonce
        let mut tampered = payload.clone();
        tampered.nonce_hex = "ffeeddccbbaa99887766554433221100".to_string();
        assert_eq!(
            verify_payment_signature(&pubkey_hex, &tampered, &sig_hex),
            Err(CryptoError::SignatureVerificationFailed)
        );

        // Tamper expiry
        let mut tampered = payload.clone();
        tampered.expires_at_epoch += 1;
        assert_eq!(
            verify_payment_signature(&pubkey_hex, &tampered, &sig_hex),
            Err(CryptoError::SignatureVerificationFailed)
        );

        // Tamper currency
        let mut tampered = payload.clone();
        tampered.currency = "USD".to_string();
        assert_eq!(
            verify_payment_signature(&pubkey_hex, &tampered, &sig_hex),
            Err(CryptoError::SignatureVerificationFailed)
        );

        // Wrong public key
        let other = Ed25519SoftwareEnclave::generate("other-key");
        assert_eq!(
            verify_payment_signature(&other.public_key_hex(), &payload, &sig_hex),
            Err(CryptoError::SignatureVerificationFailed)
        );
    }

    #[test]
    fn server_attestor_and_domain_isolation() {
        let server = ServerAttestor::from_seed("srv-attest-v1", [0x99; 32]);
        let payload = sample_payload();
        let attestation = server.attest_challenge(&payload);

        assert!(server.verify_attestation(&payload, &attestation).is_ok());
        assert!(verify_server_attestation(&server.public_key_hex(), &payload, &attestation).is_ok());

        // Tampered payload fails server attestation verification.
        let mut tampered = payload.clone();
        tampered.amount_minor = 99_999;
        assert_eq!(
            server.verify_attestation(&tampered, &attestation),
            Err(CryptoError::SignatureVerificationFailed)
        );

        // Server attestation signature MUST NOT verify as a device payment signature (domain separation).
        assert_eq!(
            verify_payment_signature(&server.public_key_hex(), &payload, &attestation),
            Err(CryptoError::SignatureVerificationFailed)
        );
    }

    #[test]
    fn context_cipher_roundtrip_and_aad_isolation() {
        let cipher = ContextCipher::new([0x7A; 32]);
        let secret = "User prefers window seat on TGV and €500 monthly dining cap";

        let blob = cipher
            .encrypt_str("usr_demo", "memory_graph_node", secret)
            .unwrap();
        let decrypted = cipher
            .decrypt_to_string("usr_demo", "memory_graph_node", &blob)
            .unwrap();
        assert_eq!(decrypted, secret);

        // Wrong user_id fails decryption.
        assert_eq!(
            cipher.decrypt("usr_other", "memory_graph_node", &blob),
            Err(CryptoError::DecryptionFailed)
        );

        // Wrong record_type fails AAD check.
        assert_eq!(
            cipher.decrypt("usr_demo", "backup_snapshot", &blob),
            Err(CryptoError::DecryptionFailed)
        );

        // Boundary-shift AAD attack fails.
        let blob_ab = cipher.encrypt("ab", "c", b"payload").unwrap();
        assert_eq!(
            cipher.decrypt("a", "bc", &blob_ab),
            Err(CryptoError::DecryptionFailed)
        );

        // Tampered ciphertext fails Poly1305 tag check.
        let mut tampered_blob = blob.clone();
        let mut ct = hex::decode(&tampered_blob.ciphertext_hex).unwrap();
        ct[0] ^= 0xFF;
        tampered_blob.ciphertext_hex = hex::encode(ct);
        assert_eq!(
            cipher.decrypt("usr_demo", "memory_graph_node", &tampered_blob),
            Err(CryptoError::DecryptionFailed)
        );

        // Unique nonces per encryption (IND-CPA).
        let blob2 = cipher
            .encrypt_str("usr_demo", "memory_graph_node", secret)
            .unwrap();
        assert_ne!(blob.nonce_hex, blob2.nonce_hex);
        assert_ne!(blob.ciphertext_hex, blob2.ciphertext_hex);
    }

    #[test]
    fn lsm_manifest_sign_and_verify() {
        let signing_key = SigningKey::from_bytes(&[0x55; 32]);
        let pubkey_hex = hex::encode(signing_key.verifying_key().to_bytes());
        let manifest = br#"{"service_id":"sncf.liquid.os","version":"1.0.0","caps":["book_rail"]}"#;

        let sig_hex = sign_lsm_manifest(&signing_key, manifest);
        assert!(verify_lsm_signature(&pubkey_hex, manifest, &sig_hex).is_ok());

        // Tampered manifest fails.
        let tampered = br#"{"service_id":"sncf.liquid.os","version":"1.0.1","caps":["book_rail"]}"#;
        assert_eq!(
            verify_lsm_signature(&pubkey_hex, tampered, &sig_hex),
            Err(CryptoError::SignatureVerificationFailed)
        );

        // Enclave helper matches free function.
        let enclave = Ed25519SoftwareEnclave::from_seed("lsm-publisher", [0x55; 32]);
        assert_eq!(enclave.sign_lsm_manifest(manifest), sig_hex);
    }

    #[test]
    fn malformed_hex_and_key_lengths_return_errors() {
        let payload = sample_payload();
        assert!(matches!(
            verify_payment_signature("not-hex!", &payload, "00"),
            Err(CryptoError::InvalidHex(_))
        ));
        assert!(matches!(
            verify_payment_signature("deadbeef", &payload, &"00".repeat(64)),
            Err(CryptoError::InvalidKeyLength {
                expected: 32,
                actual: 4
            })
        ));
        let enclave = Ed25519SoftwareEnclave::generate("k");
        assert!(matches!(
            verify_payment_signature(&enclave.public_key_hex(), &payload, "abcd"),
            Err(CryptoError::InvalidSignatureLength {
                expected: 64,
                actual: 2
            })
        ));
        assert_eq!(generate_nonce_hex(16).len(), 32);
    }
}
