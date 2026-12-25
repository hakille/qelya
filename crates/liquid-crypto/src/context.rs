use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hkdf::Hkdf;
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::{ZeroizeOnDrop, Zeroizing};

use crate::error::CryptoError;

const CONTEXT_KDF_SALT: &[u8] = b"LIQUID_CARDS_OS_CONTEXT_KDF_V1";
const CONTEXT_AAD_PREFIX: &[u8] = b"LIQUID_CONTEXT_AAD_V1";
const CURRENT_KEY_VERSION: u16 = 1;

/// Authenticated ciphertext container for encrypted Personal Memory Graph records
/// and cloud E2EE context backups.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptedContextBlob {
    pub nonce_hex: String,
    pub ciphertext_hex: String,
    pub key_version: u16,
}

/// Authenticated encryption engine combining HKDF-SHA256 per-user key derivation
/// with ChaCha20-Poly1305 AEAD bound to `(user_id, record_type)` as associated data.
#[derive(ZeroizeOnDrop)]
pub struct ContextCipher {
    master_key: [u8; 32],
}

impl ContextCipher {
    /// Creates a `ContextCipher` from a 32-byte master key.
    pub fn new(master_key: [u8; 32]) -> Self {
        Self { master_key }
    }

    /// Generates a `ContextCipher` with a fresh random 32-byte master key.
    pub fn generate() -> Self {
        let mut master_key = [0u8; 32];
        OsRng.fill_bytes(&mut master_key);
        Self { master_key }
    }

    /// Derives a user-specific 32-byte symmetric key using HKDF-SHA256.
    pub fn derive_user_key(&self, user_id: &str) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
        if user_id.is_empty() {
            return Err(CryptoError::InvalidPayload(
                "user_id must not be empty".to_string(),
            ));
        }
        let hk = Hkdf::<Sha256>::new(Some(CONTEXT_KDF_SALT), &self.master_key);
        let mut info = Vec::with_capacity(5 + user_id.len());
        info.extend_from_slice(b"user:");
        info.extend_from_slice(user_id.as_bytes());

        let mut okm = Zeroizing::new([0u8; 32]);
        hk.expand(&info, okm.as_mut())
            .map_err(|e| CryptoError::KeyDerivationFailed(e.to_string()))?;
        Ok(okm)
    }

    /// Encrypts `plaintext` for `(user_id, record_type)` using ChaCha20-Poly1305
    /// with a fresh 96-bit random nonce and length-prefixed AAD.
    pub fn encrypt(
        &self,
        user_id: &str,
        record_type: &str,
        plaintext: &[u8],
    ) -> Result<EncryptedContextBlob, CryptoError> {
        if record_type.is_empty() {
            return Err(CryptoError::InvalidPayload(
                "record_type must not be empty".to_string(),
            ));
        }
        let user_key = self.derive_user_key(user_id)?;
        let cipher = ChaCha20Poly1305::new(Key::from_slice(user_key.as_ref()));

        let mut nonce_bytes = [0u8; 12];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);

        let aad = build_aad(user_id, record_type);
        let ciphertext = cipher
            .encrypt(
                nonce,
                Payload {
                    msg: plaintext,
                    aad: &aad,
                },
            )
            .map_err(|e| CryptoError::EncryptionFailed(e.to_string()))?;

        Ok(EncryptedContextBlob {
            nonce_hex: hex::encode(nonce_bytes),
            ciphertext_hex: hex::encode(ciphertext),
            key_version: CURRENT_KEY_VERSION,
        })
    }

    /// Decrypts and authenticates an [`EncryptedContextBlob`] for `(user_id, record_type)`.
    /// Any tampering with the ciphertext, nonce, `user_id`, or `record_type` fails authentication.
    pub fn decrypt(
        &self,
        user_id: &str,
        record_type: &str,
        blob: &EncryptedContextBlob,
    ) -> Result<Vec<u8>, CryptoError> {
        if record_type.is_empty() {
            return Err(CryptoError::InvalidPayload(
                "record_type must not be empty".to_string(),
            ));
        }
        let user_key = self.derive_user_key(user_id)?;
        let cipher = ChaCha20Poly1305::new(Key::from_slice(user_key.as_ref()));

        let nonce_bytes =
            hex::decode(&blob.nonce_hex).map_err(|e| CryptoError::InvalidHex(e.to_string()))?;
        if nonce_bytes.len() != 12 {
            return Err(CryptoError::InvalidNonceLength {
                expected: 12,
                actual: nonce_bytes.len(),
            });
        }
        let ciphertext = hex::decode(&blob.ciphertext_hex)
            .map_err(|e| CryptoError::InvalidHex(e.to_string()))?;

        let nonce = Nonce::from_slice(&nonce_bytes);
        let aad = build_aad(user_id, record_type);

        cipher
            .decrypt(
                nonce,
                Payload {
                    msg: ciphertext.as_slice(),
                    aad: &aad,
                },
            )
            .map_err(|_| CryptoError::DecryptionFailed)
    }

    /// Convenience helper encrypting a UTF-8 string.
    pub fn encrypt_str(
        &self,
        user_id: &str,
        record_type: &str,
        plaintext: &str,
    ) -> Result<EncryptedContextBlob, CryptoError> {
        self.encrypt(user_id, record_type, plaintext.as_bytes())
    }

    /// Convenience helper decrypting a UTF-8 string.
    pub fn decrypt_to_string(
        &self,
        user_id: &str,
        record_type: &str,
        blob: &EncryptedContextBlob,
    ) -> Result<String, CryptoError> {
        let bytes = self.decrypt(user_id, record_type, blob)?;
        String::from_utf8(bytes)
            .map_err(|e| CryptoError::InvalidPayload(format!("invalid UTF-8 plaintext: {e}")))
    }
}

/// Builds a domain-separated, length-prefixed AAD binding both `user_id` and `record_type`
/// unambiguously (preventing boundary-shift collisions).
fn build_aad(user_id: &str, record_type: &str) -> Vec<u8> {
    let mut aad = Vec::with_capacity(CONTEXT_AAD_PREFIX.len() + 1 + 4 + user_id.len() + 4 + record_type.len());
    aad.extend_from_slice(CONTEXT_AAD_PREFIX);
    aad.push(0x00);
    let uid_len = u32::try_from(user_id.len()).expect("user_id length exceeds u32::MAX");
    aad.extend_from_slice(&uid_len.to_be_bytes());
    aad.extend_from_slice(user_id.as_bytes());
    let rt_len = u32::try_from(record_type.len()).expect("record_type length exceeds u32::MAX");
    aad.extend_from_slice(&rt_len.to_be_bytes());
    aad.extend_from_slice(record_type.as_bytes());
    aad
}
