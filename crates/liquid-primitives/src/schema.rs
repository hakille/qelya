//! Core Liquid Card schema, layering, semantic tones, and incremental `COMPONENT_PATCH` types.

use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

use crate::primitives::PrimitiveNode;
use crate::tokens::{
    TOKEN_ACCENT_ACTION, TOKEN_ACCENT_ALERT, TOKEN_ACCENT_FINANCE, TOKEN_TEXT_SECONDARY,
};
use crate::validation::{CardValidator, ValidationError};

/// Card lifecycle and Z-layer classification.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CardLayer {
    /// Persistent primary deck card (`0x01`).
    MasterDeck = 0x01,
    /// Context-driven transient overlay card (`0x02`).
    EphemeralStack = 0x02,
}

impl CardLayer {
    #[must_use]
    pub const fn to_tag(self) -> u8 {
        self as u8
    }

    pub const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            0x01 => Some(Self::MasterDeck),
            0x02 => Some(Self::EphemeralStack),
            _ => None,
        }
    }
}

/// Canonical Master Deck archetypes in Liquid Cards OS.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MasterCardKind {
    /// Financial vault, balances, subscriptions, and verified payments (`0x01`).
    VaultPay = 0x01,
    /// Dynamic daily schedule and transit margin timeline (`0x02`).
    LivingTimeline = 0x02,
    /// Active projects, tasks, and micro-action queue (`0x03`).
    ExecutionDeck = 0x03,
    /// Spatial context, nearby places, routes, and price radar (`0x04`).
    SpatialRadar = 0x04,
}

impl MasterCardKind {
    #[must_use]
    pub const fn to_tag(self) -> u8 {
        self as u8
    }

    pub const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            0x01 => Some(Self::VaultPay),
            0x02 => Some(Self::LivingTimeline),
            0x03 => Some(Self::ExecutionDeck),
            0x04 => Some(Self::SpatialRadar),
            _ => None,
        }
    }
}

/// Semantic color/intent tone mapped directly to canonical design tokens.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SemanticTone {
    /// Neutral informational styling (`#94A3B8`).
    Neutral = 0x00,
    /// Interactive action styling (`#3B82F6`).
    Action = 0x01,
    /// Verified financial / positive styling (`#10B981`).
    Finance = 0x02,
    /// Warning / attention alert styling (`#F59E0B`).
    Alert = 0x03,
}

impl SemanticTone {
    #[must_use]
    pub const fn to_tag(self) -> u8 {
        self as u8
    }

    pub const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            0x00 => Some(Self::Neutral),
            0x01 => Some(Self::Action),
            0x02 => Some(Self::Finance),
            0x03 => Some(Self::Alert),
            _ => None,
        }
    }

    /// Returns the canonical hex accent token for this semantic tone.
    #[must_use]
    pub const fn accent_hex(self) -> &'static str {
        match self {
            Self::Neutral => TOKEN_TEXT_SECONDARY,
            Self::Action => TOKEN_ACCENT_ACTION,
            Self::Finance => TOKEN_ACCENT_FINANCE,
            Self::Alert => TOKEN_ACCENT_ALERT,
        }
    }
}

/// Root schema representing a complete Liquid Card composed strictly of pre-verified primitives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardSchema {
    pub card_id: u64,
    pub title: String,
    pub subtitle: Option<String>,
    pub layer: CardLayer,
    pub master_kind: Option<MasterCardKind>,
    pub tone: SemanticTone,
    pub ttl_seconds: Option<u32>,
    pub revision: u32,
    pub nodes: Vec<PrimitiveNode>,
}

impl CardSchema {
    /// Atomically applies a [`CardPatch`] to this card, validating the resulting card before commit.
    pub fn apply_patch(&mut self, patch: &CardPatch) -> Result<(), ValidationError> {
        if patch.card_id != self.card_id {
            return Err(ValidationError::PatchCardIdMismatch {
                expected: self.card_id,
                actual: patch.card_id,
            });
        }
        if patch.target_revision != self.revision {
            return Err(ValidationError::PatchRevisionMismatch {
                expected: self.revision,
                actual: patch.target_revision,
            });
        }

        let mut candidate = self.clone();
        for op in &patch.ops {
            match op {
                PatchOp::ReplaceNode { index, node } => {
                    let idx = *index as usize;
                    if idx >= candidate.nodes.len() {
                        return Err(ValidationError::PatchIndexOutOfBounds {
                            index: idx,
                            len: candidate.nodes.len(),
                        });
                    }
                    candidate.nodes[idx] = node.clone();
                }
                PatchOp::InsertNode { index, node } => {
                    let idx = *index as usize;
                    if idx > candidate.nodes.len() {
                        return Err(ValidationError::PatchIndexOutOfBounds {
                            index: idx,
                            len: candidate.nodes.len(),
                        });
                    }
                    candidate.nodes.insert(idx, node.clone());
                }
                PatchOp::AppendNode { node } => {
                    candidate.nodes.push(node.clone());
                }
                PatchOp::RemoveNode { index } => {
                    let idx = *index as usize;
                    if idx >= candidate.nodes.len() {
                        return Err(ValidationError::PatchIndexOutOfBounds {
                            index: idx,
                            len: candidate.nodes.len(),
                        });
                    }
                    candidate.nodes.remove(idx);
                }
                PatchOp::SetHeader { title, subtitle } => {
                    candidate.title = title.clone();
                    candidate.subtitle = subtitle.clone();
                }
                PatchOp::SetTone { tone } => {
                    candidate.tone = *tone;
                }
                PatchOp::SetTtl { ttl_seconds } => {
                    candidate.ttl_seconds = *ttl_seconds;
                }
            }
        }

        candidate.revision = candidate.revision.wrapping_add(1);
        CardValidator::validate(&candidate)?;
        *self = candidate;
        Ok(())
    }
}

/// Incremental `COMPONENT_PATCH` mutation payload targeting an existing card revision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardPatch {
    pub card_id: u64,
    pub target_revision: u32,
    pub ops: Vec<PatchOp>,
}

/// Individual atomic mutation operation inside a [`CardPatch`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PatchOp {
    /// Replace node at `index` (`0x01`).
    ReplaceNode { index: u16, node: PrimitiveNode },
    /// Insert node at `index` (`0x02`).
    InsertNode { index: u16, node: PrimitiveNode },
    /// Append node at end (`0x03`).
    AppendNode { node: PrimitiveNode },
    /// Remove node at `index` (`0x04`).
    RemoveNode { index: u16 },
    /// Update card header title and subtitle (`0x05`).
    SetHeader {
        title: String,
        subtitle: Option<String>,
    },
    /// Update card semantic tone (`0x06`).
    SetTone { tone: SemanticTone },
    /// Update card TTL seconds (`0x07`).
    SetTtl { ttl_seconds: Option<u32> },
}

impl PatchOp {
    #[must_use]
    pub const fn tag(&self) -> u8 {
        match self {
            Self::ReplaceNode { .. } => 0x01,
            Self::InsertNode { .. } => 0x02,
            Self::AppendNode { .. } => 0x03,
            Self::RemoveNode { .. } => 0x04,
            Self::SetHeader { .. } => 0x05,
            Self::SetTone { .. } => 0x06,
            Self::SetTtl { .. } => 0x07,
        }
    }
}
