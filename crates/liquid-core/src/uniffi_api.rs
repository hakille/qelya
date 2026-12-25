//! UniFFI-compatible native facade ([`LiquidCoreHandle`]) for iOS (Swift) and Android (Kotlin) clients.
//!
//! Exposes a thread-safe, JSON/hex FFI boundary over the core OS state machine,
//! offline Tier 0 reflex engine, LCBP v0.1 binary decoder, and Ed25519 enclave signer.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use lcbp_protocol::{decode_frame, FrameType};
use liquid_crypto::{Ed25519SoftwareEnclave, HardwareSigner, PaymentChallengePayload};
use liquid_primitives::{decode_card_ast, decode_patch_ast, CardPatch, CardSchema};
use serde::{Deserialize, Serialize};

use crate::calculator::try_evaluate_calculator;
use crate::error::CoreError;
#[cfg(feature = "sqlite")]
use crate::memory_store::{EncryptedMemoryStore, MemoryGraphSnapshot};
use crate::quiz::try_generate_quiz;
use crate::reflex::{classify_offline_intent_with_deck, mutate_card_voice};
use crate::state::LiquidOsState;

/// Decoded LCBP frame envelope returned across the FFI boundary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DecodedLcbpEnvelope {
    CardInit {
        card_id: u64,
        card: CardSchema,
    },
    ComponentPatch {
        card_id: u64,
        patch: CardPatch,
    },
    TxChallenge {
        card_id: u64,
        payload_json: serde_json::Value,
    },
    ActionBind {
        card_id: u64,
        payload_hex: String,
    },
    CardClose {
        card_id: u64,
        payload_hex: String,
    },
}

/// UniFFI-compatible core handle managing on-device Liquid Cards OS state,
/// encrypted memory graph, offline Tier 0 reflex, calculator, quiz engine,
/// LCBP decoding, and Ed25519 signing.
pub struct LiquidCoreHandle {
    state: Mutex<LiquidOsState>,
    enclave: Ed25519SoftwareEnclave,
    #[cfg(feature = "sqlite")]
    memory: Option<EncryptedMemoryStore>,
    next_card_id: AtomicU64,
}

impl LiquidCoreHandle {
    /// Creates a ready-to-use demo handle seeded for `"usr_demo"` with an in-memory encrypted memory graph.
    pub fn new_demo() -> Result<Self, CoreError> {
        Self::with_seed([0x24; 32], [0x7A; 32])
    }

    /// Creates a handle from 64-character hex-encoded 32-byte enclave and memory master keys (UniFFI-friendly constructor).
    pub fn with_seed_hex(
        enclave_seed_hex: &str,
        memory_master_key_hex: &str,
    ) -> Result<Self, CoreError> {
        let enclave_seed = decode_32_byte_hex(enclave_seed_hex, "enclave_seed_hex")?;
        let memory_master_key =
            decode_32_byte_hex(memory_master_key_hex, "memory_master_key_hex")?;
        Self::with_seed(enclave_seed, memory_master_key)
    }

    /// Creates a handle with deterministic Ed25519 enclave and encrypted memory master keys.
    pub fn with_seed(enclave_seed: [u8; 32], memory_master_key: [u8; 32]) -> Result<Self, CoreError> {
        #[cfg(feature = "sqlite")]
        let (os_state, memory) = {
            let mut state = LiquidOsState::demo_default();
            let store = EncryptedMemoryStore::in_memory(memory_master_key)?;
            let snap = store.seed_demo_user()?;
            state.preferences = snap.preferences;
            (state, Some(store))
        };
        #[cfg(not(feature = "sqlite"))]
        let os_state = {
            let _ = memory_master_key;
            LiquidOsState::demo_default()
        };

        let enclave = Ed25519SoftwareEnclave::from_seed("mobile-enclave-v1", enclave_seed);
        Ok(Self {
            state: Mutex::new(os_state),
            enclave,
            #[cfg(feature = "sqlite")]
            memory,
            next_card_id: AtomicU64::new(50_000),
        })
    }

    /// Returns the hardware/software enclave key identifier.
    #[must_use]
    pub fn device_key_id(&self) -> String {
        self.enclave.key_id().to_string()
    }

    /// Returns the hex-encoded Ed25519 public key for server device registration.
    #[must_use]
    pub fn device_public_key_hex(&self) -> String {
        self.enclave.public_key_hex()
    }

    /// Returns the full reactive OS state snapshot serialized as JSON.
    pub fn snapshot_state_json(&self) -> Result<String, CoreError> {
        let state = self
            .state
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
        Ok(serde_json::to_string(&*state)?)
    }

    /// Returns the materialized Master Deck cards (`LivingTimeline`, `ExecutionDeck`, `SpatialRadar`) as JSON.
    pub fn master_deck_cards_json(&self) -> Result<String, CoreError> {
        let state = self
            .state
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
        Ok(serde_json::to_string(&state.master_deck.to_cards())?)
    }

    /// UniFFI canonical alias returning the materialized Master Deck cards as JSON.
    pub fn get_master_deck_json(&self) -> Result<String, CoreError> {
        self.master_deck_cards_json()
    }

    /// Returns all currently active cards on the Layer B Ephemeral Stack serialized as JSON.
    pub fn get_ephemeral_stack_json(&self) -> Result<String, CoreError> {
        let state = self
            .state
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
        Ok(serde_json::to_string(state.ephemeral_stack.active_cards())?)
    }

    /// Returns the decrypted Personal Memory Graph snapshot as JSON (when `sqlite` feature is enabled).
    #[cfg(feature = "sqlite")]
    pub fn memory_snapshot_json(&self) -> Result<String, CoreError> {
        let Some(memory) = &self.memory else {
            return Err(CoreError::NotFound("encrypted memory store".to_string()));
        };
        let user_id = {
            let state = self
                .state
                .lock()
                .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
            state.user_id.clone()
        };
        let snap: MemoryGraphSnapshot = memory.snapshot(&user_id)?;
        Ok(serde_json::to_string(&snap)?)
    }

    /// Runs the Tier 0 offline reflex classifier (including calculator, quiz, bill-split,
    /// subscriptions, schedule/transit, daily briefing, and budget pulse) and pushes any generated
    /// card onto the Ephemeral Stack.
    ///
    /// Returns `Ok(Some(classification_json))` if handled offline, or `Ok(None)` if Tier 1/2 escalation is needed.
    pub fn classify_offline_intent_json(&self, command: &str) -> Result<Option<String>, CoreError> {
        let card_id = self.next_card_id.fetch_add(1, Ordering::Relaxed);
        let mut state = self
            .state
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
        let classification = classify_offline_intent_with_deck(
            command,
            &state.preferences,
            Some(&state.master_deck.living_timeline),
            Some(&state.master_deck.execution_deck),
            None,
            card_id,
        );
        match classification {
            Some(result) => {
                state.ephemeral_stack.push_card(result.card.clone())?;
                Ok(Some(serde_json::to_string(&result)?))
            }
            None => Ok(None),
        }
    }

    /// UniFFI canonical entry point for telegraphic Omni-Input bar commands (< 20 ms offline Tier 0).
    pub fn process_telegraphic_input(&self, command: &str) -> Result<Option<String>, CoreError> {
        self.classify_offline_intent_json(command)
    }

    /// Evaluates a deterministic arithmetic, percentage, unit, currency, or tip expression offline
    /// (`CalculatorCard`, tag `0x11`), pushes the generated card onto the Ephemeral Stack, and returns its JSON.
    pub fn evaluate_calculator(&self, expression: &str) -> Result<Option<String>, CoreError> {
        let card_id = self.next_card_id.fetch_add(1, Ordering::Relaxed);
        let Some((card, _rule)) = try_evaluate_calculator(expression, card_id) else {
            return Ok(None);
        };
        let mut state = self
            .state
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
        state.ephemeral_stack.push_card(card.clone())?;
        Ok(Some(serde_json::to_string(&card)?))
    }

    /// Generates an interactive multi-question Quiz or Guided Choice card (`QuizCard`, tag `0x12`),
    /// pushes it onto the Ephemeral Stack, and returns its JSON.
    pub fn generate_quiz(&self, topic: &str) -> Result<Option<String>, CoreError> {
        let card_id = self.next_card_id.fetch_add(1, Ordering::Relaxed);
        let Some((card, _rule)) = try_generate_quiz(topic, card_id) else {
            return Ok(None);
        };
        let mut state = self
            .state
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
        state.ephemeral_stack.push_card(card.clone())?;
        Ok(Some(serde_json::to_string(&card)?))
    }

    /// Applies a direct voice mutation to an active Ephemeral Card and returns the updated card JSON.
    pub fn mutate_active_card_voice_json(
        &self,
        card_id: u64,
        command: &str,
    ) -> Result<Option<String>, CoreError> {
        let mut state = self
            .state
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
        let Some(card) = state.ephemeral_stack.get_card(card_id).cloned() else {
            return Err(CoreError::NotFound(format!("active card {card_id}")));
        };
        let Some(patch) = mutate_card_voice(&card, command) else {
            return Ok(None);
        };
        let updated = state.ephemeral_stack.apply_patch(&patch)?;
        Ok(Some(serde_json::to_string(&updated)?))
    }

    /// UniFFI canonical alias applying a direct voice mutation (`COMPONENT_PATCH`) to an active card.
    pub fn mutate_active_card_voice(
        &self,
        card_id: u64,
        command: &str,
    ) -> Result<Option<String>, CoreError> {
        self.mutate_active_card_voice_json(card_id, command)
    }

    /// Validates and pushes an externally generated card JSON onto the Ephemeral Stack.
    pub fn push_card_json(&self, card_json: &str) -> Result<(), CoreError> {
        let card: CardSchema = serde_json::from_str(card_json)?;
        let mut state = self
            .state
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
        state.ephemeral_stack.push_card(card)
    }

    /// Dismisses an active card and returns the recorded `ArchivedCardEvent` as JSON.
    pub fn dismiss_card_json(&self, card_id: u64, reason: &str) -> Result<String, CoreError> {
        let mut state = self
            .state
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
        let archived = state.ephemeral_stack.dismiss_card(card_id, reason)?;
        Ok(serde_json::to_string(&archived)?)
    }

    /// Shifts a Living Timeline event forward by +15 minutes and returns the updated event JSON.
    pub fn shift_timeline_event_15m_json(&self, event_id: &str) -> Result<String, CoreError> {
        let mut state = self
            .state
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
        let updated = state
            .master_deck
            .living_timeline
            .shift_event_15m(event_id)?;
        Ok(serde_json::to_string(&updated)?)
    }

    /// Sends a one-tap delay notice for a Living Timeline event.
    pub fn notify_timeline_contact(&self, event_id: &str) -> Result<String, CoreError> {
        let mut state = self
            .state
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
        state
            .master_deck
            .living_timeline
            .notify_contact(event_id)
    }

    /// Toggles completion on an Execution Deck project and returns the updated project JSON.
    pub fn toggle_project_completed_json(&self, project_id: &str) -> Result<String, CoreError> {
        let mut state = self
            .state
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
        let updated = state
            .master_deck
            .execution_deck
            .toggle_project_completed(project_id)?;
        Ok(serde_json::to_string(&updated)?)
    }

    /// Verifies and decrypts an LCBP v0.1 wire frame (hex-encoded) and decodes its AST payload into JSON.
    pub fn decode_lcbp_frame_json(
        &self,
        key_hex: &str,
        frame_seq: u32,
        frame_hex: &str,
    ) -> Result<String, CoreError> {
        let envelope = decode_lcbp_wire_hex(key_hex, frame_seq, frame_hex)?;
        Ok(serde_json::to_string(&envelope)?)
    }

    /// UniFFI canonical alias verifying and decoding an authenticated LCBP v0.1 binary frame.
    pub fn decode_lcbp_frame(
        &self,
        key_hex: &str,
        frame_seq: u32,
        frame_hex: &str,
    ) -> Result<String, CoreError> {
        self.decode_lcbp_frame_json(key_hex, frame_seq, frame_hex)
    }

    /// Signs a [`PaymentChallengePayload`] JSON using the on-device Ed25519 enclave and returns hex signature.
    pub fn sign_tx_challenge_hex(&self, challenge_json: &str) -> Result<String, CoreError> {
        let payload: PaymentChallengePayload = serde_json::from_str(challenge_json)?;
        let sig_hex = self.enclave.sign_payment_challenge(&payload)?;
        Ok(sig_hex)
    }

    /// UniFFI canonical alias signing a server-issued `TX_CHALLENGE` JSON with the device Ed25519 enclave.
    pub fn sign_tx_challenge(&self, challenge_json: &str) -> Result<String, CoreError> {
        self.sign_tx_challenge_hex(challenge_json)
    }
}

fn decode_32_byte_hex(hex_str: &str, field_name: &str) -> Result<[u8; 32], CoreError> {
    let bytes = hex::decode(hex_str.trim())?;
    if bytes.len() != 32 {
        return Err(CoreError::InvalidInput(format!(
            "{field_name} must be 32 bytes (64 hex chars), got {} bytes",
            bytes.len()
        )));
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    Ok(out)
}

/// Decodes a hex-encoded LCBP v0.1 frame with ChaCha20-Poly1305 verification into a typed envelope.
pub fn decode_lcbp_wire_hex(
    key_hex: &str,
    frame_seq: u32,
    frame_hex: &str,
) -> Result<DecodedLcbpEnvelope, CoreError> {
    let key_bytes = hex::decode(key_hex.trim())?;
    if key_bytes.len() != 32 {
        return Err(CoreError::InvalidInput(format!(
            "LCBP key must be 32 bytes (64 hex chars), got {} bytes",
            key_bytes.len()
        )));
    }
    let mut key = [0u8; 32];
    key.copy_from_slice(&key_bytes);

    let wire = hex::decode(frame_hex.trim())?;
    let frame = decode_frame(&key, frame_seq, &wire)?;

    match frame.frame_type {
        FrameType::CardInit => {
            let card = decode_card_ast(&frame.payload)?;
            Ok(DecodedLcbpEnvelope::CardInit {
                card_id: frame.card_id,
                card,
            })
        }
        FrameType::ComponentPatch => {
            let patch = decode_patch_ast(&frame.payload)?;
            Ok(DecodedLcbpEnvelope::ComponentPatch {
                card_id: frame.card_id,
                patch,
            })
        }
        FrameType::TxChallenge => {
            let payload_json: serde_json::Value = serde_json::from_slice(&frame.payload)?;
            Ok(DecodedLcbpEnvelope::TxChallenge {
                card_id: frame.card_id,
                payload_json,
            })
        }
        FrameType::ActionBind => Ok(DecodedLcbpEnvelope::ActionBind {
            card_id: frame.card_id,
            payload_hex: hex::encode(&frame.payload),
        }),
        FrameType::CardClose => Ok(DecodedLcbpEnvelope::CardClose {
            card_id: frame.card_id,
            payload_hex: hex::encode(&frame.payload),
        }),
    }
}
