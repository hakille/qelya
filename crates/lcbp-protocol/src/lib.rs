//! LCBP v0.1 — Liquid Card Binary Protocol.
//!
//! Binary wire layout:
//! - `Magic` (1 byte): `0x4C` (`'L'`)
//! - `Version` (1 byte): `0x01` (v0.1)
//! - `FrameType / OpCode` (1 byte): `0x01..=0x05`
//! - `CardID` (8 bytes, big-endian `u64`)
//! - `PayloadLength` (canonical unsigned LEB128 varint, 1..=4 bytes, hard max `262_144` bytes)
//! - `Encrypted Payload` (`N` bytes, ChaCha20-Poly1305 ciphertext)
//! - `AuthTag` (16 bytes, detached Poly1305 authentication tag)
//!
//! AEAD construction:
//! - Cipher: ChaCha20-Poly1305 (`chacha20poly1305`)
//! - AAD: exact raw header bytes (`magic || version || opcode || card_id_be || varint_len`)
//! - Nonce (12 bytes): `card_id_be[0..8] || frame_seq_be[0..4]`

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

#[cfg(feature = "std")]
extern crate std;

pub mod error;
pub mod stream;
pub mod varint;

use alloc::vec::Vec;
use chacha20poly1305::aead::{AeadInPlace, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce, Tag};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

pub use crate::error::LcbpError;
pub use crate::stream::{LcbpStreamDecoder, DEFAULT_MAX_BUFFER_LEN};
pub use crate::varint::{decode_varint_u32, encode_varint_u32, MAX_VARINT_LEN};

/// LCBP magic byte (`'L'`).
pub const LCBP_MAGIC: u8 = 0x4C;

/// LCBP protocol version v0.1.
pub const LCBP_VERSION: u8 = 0x01;

/// Hard maximum payload length (256 KiB) to prevent allocation DoS.
pub const MAX_PAYLOAD_LEN: usize = 262_144;

/// Length in bytes of the detached ChaCha20-Poly1305 authentication tag.
pub const AUTH_TAG_LEN: usize = 16;

/// Fixed prefix length before the LEB128 payload-length varint (`magic + version + opcode + card_id`).
pub const FIXED_HEADER_PREFIX_LEN: usize = 11;

/// Minimum header length in bytes (11-byte prefix + 1-byte varint).
pub const MIN_HEADER_LEN: usize = FIXED_HEADER_PREFIX_LEN + 1;

/// Maximum header length in bytes (11-byte prefix + 4-byte varint).
pub const MAX_HEADER_LEN: usize = FIXED_HEADER_PREFIX_LEN + MAX_VARINT_LEN;

/// Minimum total frame length in bytes (12-byte header + 0-byte payload + 16-byte tag).
pub const MIN_FRAME_LEN: usize = MIN_HEADER_LEN + AUTH_TAG_LEN;

/// LCBP v0.1 frame opcode.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum FrameType {
    /// Initial card materialization payload (`0x01`).
    CardInit = 0x01,
    /// Incremental component mutation patch (`0x02`).
    ComponentPatch = 0x02,
    /// Interactive action binding / intent dispatch (`0x03`).
    ActionBind = 0x03,
    /// Signed payment / security transaction challenge (`0x04`).
    TxChallenge = 0x04,
    /// Card teardown / dismissal (`0x05`).
    CardClose = 0x05,
}

impl FrameType {
    /// Converts the frame type into its wire opcode byte.
    #[must_use]
    pub const fn to_byte(self) -> u8 {
        self as u8
    }

    /// Parses a wire opcode byte into a [`FrameType`].
    pub const fn from_byte(byte: u8) -> Result<Self, LcbpError> {
        match byte {
            0x01 => Ok(Self::CardInit),
            0x02 => Ok(Self::ComponentPatch),
            0x03 => Ok(Self::ActionBind),
            0x04 => Ok(Self::TxChallenge),
            0x05 => Ok(Self::CardClose),
            other => Err(LcbpError::UnknownFrameType(other)),
        }
    }

    /// Human-readable canonical wire label for telemetry.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CardInit => "CARD_INIT",
            Self::ComponentPatch => "COMPONENT_PATCH",
            Self::ActionBind => "ACTION_BIND",
            Self::TxChallenge => "TX_CHALLENGE",
            Self::CardClose => "CARD_CLOSE",
        }
    }
}

/// Decoded LCBP v0.1 frame carrying plaintext payload bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct LcbpFrame {
    /// Wire operation code.
    pub frame_type: FrameType,
    /// Target card identifier.
    pub card_id: u64,
    /// Authenticated plaintext payload bytes.
    pub payload: Vec<u8>,
}

impl LcbpFrame {
    /// Creates a new [`LcbpFrame`].
    #[must_use]
    pub fn new(frame_type: FrameType, card_id: u64, payload: Vec<u8>) -> Self {
        Self {
            frame_type,
            card_id,
            payload,
        }
    }
}

/// Unauthenticated header telemetry extracted from raw wire bytes without decrypting the payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct FrameHeaderSummary {
    /// Wire magic byte (always `0x4C`).
    pub magic: u8,
    /// Wire protocol version (always `0x01`).
    pub version: u8,
    /// Decoded opcode.
    pub frame_type: FrameType,
    /// Target card identifier.
    pub card_id: u64,
    /// Declared payload length in bytes (<= `MAX_PAYLOAD_LEN`).
    pub payload_len: usize,
    /// Exact header byte length (12..=15 bytes), also the AAD slice length.
    pub header_len: usize,
    /// Total expected frame byte length (`header_len + payload_len + AUTH_TAG_LEN`).
    pub total_frame_len: usize,
}

/// Constructs the deterministic 12-byte ChaCha20-Poly1305 nonce:
/// `[card_id_be[0..8], frame_seq_be[0..4]]`.
#[must_use]
pub fn build_nonce(card_id: u64, frame_seq: u32) -> [u8; 12] {
    let mut nonce = [0u8; 12];
    nonce[..8].copy_from_slice(&card_id.to_be_bytes());
    nonce[8..12].copy_from_slice(&frame_seq.to_be_bytes());
    nonce
}

/// Inspects and validates an LCBP v0.1 frame header from raw wire bytes for live wire telemetry.
///
/// Succeeds as soon as the full header (12..=15 bytes) is present and valid, even if payload
/// or authentication tag bytes have not arrived yet.
pub fn inspect_frame_header(raw: &[u8]) -> Result<FrameHeaderSummary, LcbpError> {
    if raw.is_empty() {
        return Err(LcbpError::Incomplete {
            expected: Some(MIN_HEADER_LEN),
            available: 0,
        });
    }
    if raw[0] != LCBP_MAGIC {
        return Err(LcbpError::InvalidMagic(raw[0]));
    }
    if raw.len() < 2 {
        return Err(LcbpError::Incomplete {
            expected: Some(MIN_HEADER_LEN),
            available: 1,
        });
    }
    if raw[1] != LCBP_VERSION {
        return Err(LcbpError::UnsupportedVersion(raw[1]));
    }
    if raw.len() < 3 {
        return Err(LcbpError::Incomplete {
            expected: Some(MIN_HEADER_LEN),
            available: 2,
        });
    }
    let frame_type = FrameType::from_byte(raw[2])?;
    if raw.len() < FIXED_HEADER_PREFIX_LEN {
        return Err(LcbpError::Incomplete {
            expected: Some(MIN_HEADER_LEN),
            available: raw.len(),
        });
    }

    let mut card_id_bytes = [0u8; 8];
    card_id_bytes.copy_from_slice(&raw[3..11]);
    let card_id = u64::from_be_bytes(card_id_bytes);

    let (payload_len_u32, varint_len) = match decode_varint_u32(&raw[FIXED_HEADER_PREFIX_LEN..]) {
        Ok(res) => res,
        Err(LcbpError::Incomplete { .. }) => {
            return Err(LcbpError::Incomplete {
                expected: Some(raw.len() + 1),
                available: raw.len(),
            });
        }
        Err(err) => return Err(err),
    };

    let payload_len = payload_len_u32 as usize;
    if payload_len > MAX_PAYLOAD_LEN {
        return Err(LcbpError::PayloadTooLarge {
            len: payload_len,
            max: MAX_PAYLOAD_LEN,
        });
    }

    let header_len = FIXED_HEADER_PREFIX_LEN + varint_len;
    let total_frame_len = header_len + payload_len + AUTH_TAG_LEN;

    Ok(FrameHeaderSummary {
        magic: LCBP_MAGIC,
        version: LCBP_VERSION,
        frame_type,
        card_id,
        payload_len,
        header_len,
        total_frame_len,
    })
}

/// Encodes and authenticates an [`LcbpFrame`] into LCBP v0.1 wire bytes using ChaCha20-Poly1305.
pub fn encode_frame(
    key: &[u8; 32],
    frame_seq: u32,
    frame: &LcbpFrame,
) -> Result<Vec<u8>, LcbpError> {
    let payload_len = frame.payload.len();
    if payload_len > MAX_PAYLOAD_LEN {
        return Err(LcbpError::PayloadTooLarge {
            len: payload_len,
            max: MAX_PAYLOAD_LEN,
        });
    }

    let mut header = Vec::with_capacity(MAX_HEADER_LEN);
    header.push(LCBP_MAGIC);
    header.push(LCBP_VERSION);
    header.push(frame.frame_type.to_byte());
    header.extend_from_slice(&frame.card_id.to_be_bytes());
    encode_varint_u32(payload_len as u32, &mut header)?;

    let mut ciphertext = frame.payload.clone();
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let nonce_bytes = build_nonce(frame.card_id, frame_seq);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let tag = cipher
        .encrypt_in_place_detached(nonce, &header, &mut ciphertext)
        .map_err(|_| LcbpError::AuthenticationFailed)?;

    let mut wire = Vec::with_capacity(header.len() + ciphertext.len() + AUTH_TAG_LEN);
    wire.extend_from_slice(&header);
    wire.extend_from_slice(&ciphertext);
    wire.extend_from_slice(tag.as_slice());

    Ok(wire)
}

/// Verifies and decrypts a single complete LCBP v0.1 wire frame.
pub fn decode_frame(
    key: &[u8; 32],
    frame_seq: u32,
    raw: &[u8],
) -> Result<LcbpFrame, LcbpError> {
    let summary = inspect_frame_header(raw)?;

    if raw.len() < summary.total_frame_len {
        return Err(LcbpError::Incomplete {
            expected: Some(summary.total_frame_len),
            available: raw.len(),
        });
    }
    if raw.len() > summary.total_frame_len {
        return Err(LcbpError::TrailingBytes {
            expected: summary.total_frame_len,
            actual: raw.len(),
        });
    }

    let header = &raw[..summary.header_len];
    let payload_end = summary.header_len + summary.payload_len;
    let ciphertext = &raw[summary.header_len..payload_end];
    let tag_bytes = &raw[payload_end..summary.total_frame_len];

    let mut plaintext = ciphertext.to_vec();
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let nonce_bytes = build_nonce(summary.card_id, frame_seq);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let tag = Tag::from_slice(tag_bytes);

    cipher
        .decrypt_in_place_detached(nonce, header, &mut plaintext, tag)
        .map_err(|_| LcbpError::AuthenticationFailed)?;

    Ok(LcbpFrame {
        frame_type: summary.frame_type,
        card_id: summary.card_id,
        payload: plaintext,
    })
}
