//! Liquid Cards OS Foundation Primitives.
//!
//! Provides:
//! - Canonical Design System tokens (`#0A0F1D` .. `#F59E0B`)
//! - Core schema types (`CardSchema`, `CardLayer`, `MasterCardKind`, `SemanticTone`, `CardPatch`)
//! - Strict `PrimitiveNode` enum covering all 21 Atomic Pre-Verified Primitives (`0x01..=0x15`)
//! - Rust-verified `SplitAllocator` cent-conservation arithmetic
//! - Compact Binary AST codec (`encode_card_ast`, `decode_card_ast`, `encode_patch_ast`, `decode_patch_ast`)
//! - `CardValidator` enforcing payment, option selector, cent-conservation, and generative UI invariants

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

#[cfg(feature = "std")]
extern crate std;

pub mod ast;
pub mod primitives;
pub mod schema;
pub mod tokens;
pub mod validation;

pub use crate::ast::{
    decode_card_ast, decode_patch_ast, encode_card_ast, encode_patch_ast, AstCodecError,
    AST_FORMAT_VERSION, AST_KIND_CARD, AST_KIND_PATCH, MAX_AST_COLLECTION_LEN, MAX_AST_STRING_LEN,
};
pub use crate::primitives::{
    ActionChip, ActionChipRow, AlertBanner, CalcSlider, CalculatorCard, DailyWeather, DataTable,
    FilteredList, FilteredListItem, GeoPoint, HeaderStat, HourlyWeather, KeyFact, KnowledgeCard,
    KnowledgeSection, KnowledgeSource, MapMarker, OptionSelector, PermissionGateCard,
    PriceComparator, PriceHistoryPoint, PrimitiveNode, ProgressSkeleton, ProjectMicroAction,
    QrPayBadge, QuizCard, QuizOption, QuizQuestion, SelectableOption, SpatialMiniMap,
    SplitAllocator, SplitParticipant, SubscriptionGuard, SubscriptionStatus, TimeSlot,
    TimeSlotPicker, TimelineEvent, TimelineEventStatus, TimelineStream, VerifiedPayTrigger,
    WeatherWidget, MIN_VERIFIED_PAY_HOLD_MS,
};
pub use crate::schema::{CardLayer, CardPatch, CardSchema, MasterCardKind, PatchOp, SemanticTone};
pub use crate::tokens::{
    DesignTokens, CANONICAL_PALETTE, DESIGN_TOKENS, TOKEN_ACCENT_ACTION, TOKEN_ACCENT_ALERT,
    TOKEN_ACCENT_FINANCE, TOKEN_BG_CANVAS, TOKEN_BG_SURFACE, TOKEN_BORDER_SUBTLE,
    TOKEN_TEXT_PRIMARY, TOKEN_TEXT_SECONDARY,
};
pub use crate::validation::{is_valid_iso_currency, CardValidator, ValidationError};

use lcbp_protocol::{FrameType, LcbpFrame};

/// Encodes a [`CardSchema`] into an LCBP `CardInit` frame payload after validating it.
pub fn card_to_lcbp_frame(card: &CardSchema) -> Result<LcbpFrame, CardFrameError> {
    CardValidator::validate(card).map_err(CardFrameError::Validation)?;
    let payload = encode_card_ast(card).map_err(CardFrameError::Codec)?;
    Ok(LcbpFrame::new(FrameType::CardInit, card.card_id, payload))
}

/// Encodes a [`CardPatch`] into an LCBP `ComponentPatch` frame payload.
pub fn patch_to_lcbp_frame(patch: &CardPatch) -> Result<LcbpFrame, AstCodecError> {
    let payload = encode_patch_ast(patch)?;
    Ok(LcbpFrame::new(
        FrameType::ComponentPatch,
        patch.card_id,
        payload,
    ))
}

/// Combined error returned when validating and framing a [`CardSchema`] into LCBP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardFrameError {
    Validation(ValidationError),
    Codec(AstCodecError),
}

impl core::fmt::Display for CardFrameError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Validation(e) => write!(f, "card validation failed: {e}"),
            Self::Codec(e) => write!(f, "card AST encoding failed: {e}"),
        }
    }
}

impl core::error::Error for CardFrameError {}
