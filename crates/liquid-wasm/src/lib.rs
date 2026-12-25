//! WebAssembly (`wasm-bindgen`) bindings for Liquid Cards OS.
//!
//! Exposes the exact same verified Rust core logic for browsers and viral shareable Web Cards:
//! - [`decode_lcbp_frame_json`]: ChaCha20-Poly1305 AEAD verification & binary AST decoding of LCBP v0.1 frames
//! - [`rebalance_split_json`]: Rust cent-verified [`SplitAllocator`] rebalancing (`sum == total`)
//! - [`classify_offline_intent_json`]: Tier 0 on-device offline telegraphic intent classifier
//! - [`mutate_card_voice_json`]: Direct Voice Mutation Engine producing atomic [`CardPatch`]
//! - [`sign_tx_challenge_hex`]: Deterministic Ed25519 `TX_CHALLENGE` signing over canonical digests

use lcbp_protocol::LcbpError;
use liquid_core::{
    classify_offline_intent, decode_lcbp_wire_hex, mutate_card_voice, CoreError, UserPreferences,
};
use liquid_crypto::{CryptoError, Ed25519SoftwareEnclave, HardwareSigner, PaymentChallengePayload};
use liquid_primitives::{CardSchema, SplitAllocator, ValidationError};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use wasm_bindgen::prelude::*;

/// Typed error returned by the pure-Rust host-testable entrypoints in `liquid-wasm`.
#[derive(Debug, Error)]
pub enum WasmBridgeError {
    #[error("core error: {0}")]
    Core(#[from] CoreError),

    #[error("crypto error: {0}")]
    Crypto(#[from] CryptoError),

    #[error("LCBP error: {0}")]
    Lcbp(#[from] LcbpError),

    #[error("validation error: {0}")]
    Validation(#[from] ValidationError),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("hex error: {0}")]
    Hex(#[from] hex::FromHexError),

    #[error("invalid argument: {0}")]
    InvalidArgument(String),
}

/// JSON envelope returned by [`classify_offline_intent_json`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OfflineIntentResponse {
    pub matched: bool,
    pub classification: Option<liquid_core::ReflexClassification>,
}

/// Pure-Rust implementation of [`decode_lcbp_frame_json`], directly testable on host targets.
pub fn decode_lcbp_frame_to_json(
    key_hex: &str,
    frame_seq: u32,
    frame_hex: &str,
) -> Result<String, WasmBridgeError> {
    let envelope = decode_lcbp_wire_hex(key_hex, frame_seq, frame_hex)?;
    Ok(serde_json::to_string(&envelope)?)
}

/// Pure-Rust implementation of [`rebalance_split_json`], directly testable on host targets.
pub fn rebalance_split_to_json(
    allocator_json: &str,
    participant_id: Option<&str>,
    new_share_minor: Option<i64>,
) -> Result<String, WasmBridgeError> {
    let mut allocator: SplitAllocator = serde_json::from_str(allocator_json)?;
    match (participant_id, new_share_minor) {
        (Some(pid), Some(share)) if !pid.trim().is_empty() => {
            allocator.update_participant_share(pid, share)?;
        }
        _ => {
            allocator.rebalance_equal()?;
        }
    }
    allocator.validate_exact_sum()?;
    Ok(serde_json::to_string(&allocator)?)
}

/// Pure-Rust implementation of [`classify_offline_intent_json`], directly testable on host targets.
pub fn classify_offline_intent_to_json(
    input: &str,
    prefs_json: Option<&str>,
    card_id: u64,
) -> Result<String, WasmBridgeError> {
    let prefs = match prefs_json {
        Some(raw) if !raw.trim().is_empty() => serde_json::from_str::<UserPreferences>(raw)?,
        _ => UserPreferences::demo_default(),
    };
    let classification = classify_offline_intent(input, &prefs, None, None, card_id);
    let response = OfflineIntentResponse {
        matched: classification.is_some(),
        classification,
    };
    Ok(serde_json::to_string(&response)?)
}

/// Pure-Rust implementation of [`mutate_card_voice_json`], directly testable on host targets.
pub fn mutate_card_voice_to_json(card_json: &str, command: &str) -> Result<String, WasmBridgeError> {
    let mut card: CardSchema = serde_json::from_str(card_json)?;
    let Some(patch) = mutate_card_voice(&card, command) else {
        return Ok(serde_json::json!({ "mutated": false }).to_string());
    };
    card.apply_patch(&patch)?;
    Ok(serde_json::json!({
        "mutated": true,
        "patch": patch,
        "card": card,
    })
    .to_string())
}

/// Pure-Rust implementation of [`sign_tx_challenge_hex`], directly testable on host targets.
pub fn sign_tx_challenge_to_hex(
    seed_hex: &str,
    key_id: &str,
    challenge_json: &str,
) -> Result<String, WasmBridgeError> {
    let seed_bytes = hex::decode(seed_hex.trim())?;
    if seed_bytes.len() != 32 {
        return Err(WasmBridgeError::InvalidArgument(format!(
            "Ed25519 seed must be 32 bytes (64 hex chars), got {} bytes",
            seed_bytes.len()
        )));
    }
    let mut seed = [0u8; 32];
    seed.copy_from_slice(&seed_bytes);
    let enclave = Ed25519SoftwareEnclave::from_seed(key_id, seed);
    let payload: PaymentChallengePayload = serde_json::from_str(challenge_json)?;
    let signature_hex = enclave.sign_payment_challenge(&payload)?;
    Ok(signature_hex)
}

/// Pure-Rust helper deriving the hex Ed25519 public key from a 32-byte hex seed.
pub fn derive_public_key_to_hex(seed_hex: &str, key_id: &str) -> Result<String, WasmBridgeError> {
    let seed_bytes = hex::decode(seed_hex.trim())?;
    if seed_bytes.len() != 32 {
        return Err(WasmBridgeError::InvalidArgument(format!(
            "Ed25519 seed must be 32 bytes (64 hex chars), got {} bytes",
            seed_bytes.len()
        )));
    }
    let mut seed = [0u8; 32];
    seed.copy_from_slice(&seed_bytes);
    let enclave = Ed25519SoftwareEnclave::from_seed(key_id, seed);
    Ok(enclave.public_key_hex())
}

/// Decodes and authenticates a hex-encoded LCBP v0.1 binary frame into a JSON envelope.
#[wasm_bindgen]
pub fn decode_lcbp_frame_json(
    key_hex: &str,
    frame_seq: u32,
    frame_hex: &str,
) -> Result<String, JsValue> {
    decode_lcbp_frame_to_json(key_hex, frame_seq, frame_hex)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Rebalances a [`SplitAllocator`] JSON payload in Rust with strict cent-level conservation.
#[wasm_bindgen]
pub fn rebalance_split_json(
    allocator_json: &str,
    participant_id: Option<String>,
    new_share_minor: Option<i64>,
) -> Result<String, JsValue> {
    rebalance_split_to_json(allocator_json, participant_id.as_deref(), new_share_minor)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Runs the Tier 0 offline telegraphic reflex classifier and returns a JSON response.
#[wasm_bindgen]
pub fn classify_offline_intent_json(
    input: &str,
    prefs_json: Option<String>,
    card_id: u64,
) -> Result<String, JsValue> {
    classify_offline_intent_to_json(input, prefs_json.as_deref(), card_id)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Applies an in-place Direct Voice Mutation to a serialized [`CardSchema`].
#[wasm_bindgen]
pub fn mutate_card_voice_json(card_json: &str, command: &str) -> Result<String, JsValue> {
    mutate_card_voice_to_json(card_json, command).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Signs a serialized [`PaymentChallengePayload`] with a 32-byte Ed25519 seed (hex) and returns the signature hex.
#[wasm_bindgen]
pub fn sign_tx_challenge_hex(
    seed_hex: &str,
    key_id: &str,
    challenge_json: &str,
) -> Result<String, JsValue> {
    sign_tx_challenge_to_hex(seed_hex, key_id, challenge_json)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Derives the Ed25519 public key hex corresponding to `seed_hex` for browser/Web Card registration.
#[wasm_bindgen]
pub fn derive_public_key_hex(seed_hex: &str, key_id: &str) -> Result<String, JsValue> {
    derive_public_key_to_hex(seed_hex, key_id).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[cfg(test)]
mod tests {
    use lcbp_protocol::encode_frame;
    use liquid_core::DecodedLcbpEnvelope;
    use liquid_crypto::verify_payment_signature;
    use liquid_primitives::{card_to_lcbp_frame, SplitParticipant};

    use super::*;

    #[test]
    fn wasm_bridge_decodes_authenticated_lcbp_frame_and_rejects_tamper() {
        let resp_json = classify_offline_intent_to_json("split 48 3", None, 4242).unwrap();
        let resp: OfflineIntentResponse = serde_json::from_str(&resp_json).unwrap();
        assert!(resp.matched);
        let card = resp.classification.unwrap().card;

        let key = [0x99u8; 32];
        let lcbp_frame = card_to_lcbp_frame(&card).unwrap();
        let wire = encode_frame(&key, 3, &lcbp_frame).unwrap();

        let decoded_json =
            decode_lcbp_frame_to_json(&hex::encode(key), 3, &hex::encode(&wire)).unwrap();
        let envelope: DecodedLcbpEnvelope = serde_json::from_str(&decoded_json).unwrap();
        assert_eq!(
            envelope,
            DecodedLcbpEnvelope::CardInit {
                card_id: 4242,
                card,
            }
        );

        // Tamper 1 bit in wire frame -> must fail Poly1305 authentication.
        let mut tampered = wire;
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert!(decode_lcbp_frame_to_json(&hex::encode(key), 3, &hex::encode(tampered)).is_err());
    }

    #[test]
    fn wasm_bridge_rebalances_split_with_exact_cent_conservation() {
        let alloc = SplitAllocator {
            total_minor: 10_000,
            currency: "EUR".to_string(),
            participants: vec![
                SplitParticipant {
                    id: "p_me".to_string(),
                    name: "Moi".to_string(),
                    share_minor: 0,
                    locked: false,
                    paid: false,
                },
                SplitParticipant {
                    id: "p_1".to_string(),
                    name: "Camille".to_string(),
                    share_minor: 0,
                    locked: false,
                    paid: false,
                },
                SplitParticipant {
                    id: "p_2".to_string(),
                    name: "Léo".to_string(),
                    share_minor: 0,
                    locked: false,
                    paid: false,
                },
            ],
        };
        let alloc_json = serde_json::to_string(&alloc).unwrap();

        // Equal rebalance of 100.00 EUR across 3 -> 3334 + 3333 + 3333 = 10000
        let equal_json = rebalance_split_to_json(&alloc_json, None, None).unwrap();
        let equal: SplitAllocator = serde_json::from_str(&equal_json).unwrap();
        assert_eq!(equal.participants[0].share_minor, 3_334);
        assert_eq!(equal.participants[1].share_minor, 3_333);
        assert_eq!(equal.participants[2].share_minor, 3_333);
        equal.validate_exact_sum().unwrap();

        // Update Camille's share to 40.00 EUR -> Moi & Léo rebalance to 30.00 each
        let custom_json = rebalance_split_to_json(&equal_json, Some("p_1"), Some(4_000)).unwrap();
        let custom: SplitAllocator = serde_json::from_str(&custom_json).unwrap();
        assert_eq!(custom.participants[1].share_minor, 4_000);
        assert!(custom.participants[1].locked);
        assert_eq!(custom.participants[0].share_minor, 3_000);
        assert_eq!(custom.participants[2].share_minor, 3_000);
        custom.validate_exact_sum().unwrap();
    }

    #[test]
    fn wasm_bridge_signs_and_verifies_ed25519_tx_challenge() {
        let seed_hex = hex::encode([0x42u8; 32]);
        let pubkey_hex = derive_public_key_to_hex(&seed_hex, "web-card-key").unwrap();
        let payload = PaymentChallengePayload {
            challenge_id: "chg_web_001".to_string(),
            amount_minor: 1_600,
            currency: "EUR".to_string(),
            merchant_id: "mrc_split_camille".to_string(),
            nonce_hex: "0123456789abcdef0123456789abcdef".to_string(),
            expires_at_epoch: 1_900_000_000,
        };
        let payload_json = serde_json::to_string(&payload).unwrap();

        let sig_hex = sign_tx_challenge_to_hex(&seed_hex, "web-card-key", &payload_json).unwrap();
        assert_eq!(sig_hex.len(), 128);
        assert!(verify_payment_signature(&pubkey_hex, &payload, &sig_hex).is_ok());

        // Invalid seed length is rejected cleanly.
        assert!(sign_tx_challenge_to_hex("deadbeef", "k", &payload_json).is_err());
    }

    #[test]
    fn wasm_bridge_voice_mutation_and_unmatched_offline_intent() {
        let unmatched_json = classify_offline_intent_to_json("resto 15e 5min", None, 4243).unwrap();
        let unmatched: OfflineIntentResponse = serde_json::from_str(&unmatched_json).unwrap();
        assert!(!unmatched.matched);

        let sub_json = classify_offline_intent_to_json("abo netflix stop", None, 4244).unwrap();
        let sub_resp: OfflineIntentResponse = serde_json::from_str(&sub_json).unwrap();
        let card_json = serde_json::to_string(&sub_resp.classification.unwrap().card).unwrap();
        let mutated_json = mutate_card_voice_to_json(&card_json, "plafonne à 12 euros").unwrap();
        let mutated: serde_json::Value = serde_json::from_str(&mutated_json).unwrap();
        assert_eq!(mutated["mutated"], true);
        assert_eq!(mutated["card"]["revision"], 2);
    }
}
