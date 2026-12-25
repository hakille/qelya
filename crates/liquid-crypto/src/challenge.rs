use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Domain separator for client hardware/enclave payment challenge signatures.
pub const TX_DOMAIN_SEPARATOR: &[u8] = b"LIQUID_CARDS_OS_TX_V1";

/// Distinct domain separator for server attestation of issued payment challenges.
/// Separating this domain from `TX_DOMAIN_SEPARATOR` ensures a server attestation
/// signature can never be replayed as a device payment authorization signature.
pub const SERVER_ATTESTATION_DOMAIN_SEPARATOR: &[u8] = b"LIQUID_CARDS_OS_SERVER_ATTEST_V1";

/// Canonical payment challenge payload signed by both the server attestor
/// (to prove origin of `VerifiedPayTrigger`) and the user's hardware/enclave key
/// (to authorize execution of the exact payment).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaymentChallengePayload {
    pub challenge_id: String,
    pub amount_minor: i64,
    pub currency: String,
    pub merchant_id: String,
    pub nonce_hex: String,
    pub expires_at_epoch: i64,
}

impl PaymentChallengePayload {
    /// Produces a deterministic, unambiguous, length-prefixed canonical byte encoding.
    ///
    /// Format (all integers big-endian):
    /// - `u32 len(challenge_id)` || `challenge_id`
    /// - `i64 amount_minor`
    /// - `u32 len(currency)` || `currency`
    /// - `u32 len(merchant_id)` || `merchant_id`
    /// - `u32 len(nonce_hex)` || `nonce_hex`
    /// - `i64 expires_at_epoch`
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let capacity = 4
            + self.challenge_id.len()
            + 8
            + 4
            + self.currency.len()
            + 4
            + self.merchant_id.len()
            + 4
            + self.nonce_hex.len()
            + 8;
        let mut out = Vec::with_capacity(capacity);
        write_len_prefixed(&mut out, self.challenge_id.as_bytes());
        out.extend_from_slice(&self.amount_minor.to_be_bytes());
        write_len_prefixed(&mut out, self.currency.as_bytes());
        write_len_prefixed(&mut out, self.merchant_id.as_bytes());
        write_len_prefixed(&mut out, self.nonce_hex.as_bytes());
        out.extend_from_slice(&self.expires_at_epoch.to_be_bytes());
        out
    }

    /// Computes the domain-separated SHA-256 digest used for device payment signing:
    /// `SHA256("LIQUID_CARDS_OS_TX_V1" || 0x00 || canonical_bytes())`.
    pub fn canonical_digest(&self) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(TX_DOMAIN_SEPARATOR);
        hasher.update([0x00]);
        hasher.update(self.canonical_bytes());
        hasher.finalize().into()
    }

    /// Computes the domain-separated SHA-256 digest used for server attestation:
    /// `SHA256("LIQUID_CARDS_OS_SERVER_ATTEST_V1" || 0x00 || canonical_bytes())`.
    pub fn server_attestation_digest(&self) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(SERVER_ATTESTATION_DOMAIN_SEPARATOR);
        hasher.update([0x00]);
        hasher.update(self.canonical_bytes());
        hasher.finalize().into()
    }
}

#[inline]
fn write_len_prefixed(buf: &mut Vec<u8>, bytes: &[u8]) {
    let len = u32::try_from(bytes.len()).expect("field length exceeds u32::MAX");
    buf.extend_from_slice(&len.to_be_bytes());
    buf.extend_from_slice(bytes);
}
