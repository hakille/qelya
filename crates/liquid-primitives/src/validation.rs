//! Strict validation rules for [`CardSchema`] and pre-verified UI primitives.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::primitives::{
    CalculatorCard, DataTable, KnowledgeCard, OptionSelector, PermissionGateCard, PriceComparator,
    PrimitiveNode, QrPayBadge, QuizCard, SpatialMiniMap, SubscriptionGuard, SubscriptionStatus,
    VerifiedPayTrigger, WeatherWidget, MIN_VERIFIED_PAY_HOLD_MS,
};
use crate::schema::{CardLayer, CardSchema};

/// Returns `true` when `currency` is a strict 3-character uppercase ASCII ISO-4217 code (e.g. `"EUR"`).
#[must_use]
pub fn is_valid_iso_currency(currency: &str) -> bool {
    currency.len() == 3 && currency.bytes().all(|b| b.is_ascii_uppercase())
}

/// Validation failure returned by [`CardValidator`], [`SplitAllocator`], or [`CardSchema::apply_patch`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    EmptyCardTitle,
    MissingMasterCardKind,
    InvalidCurrency {
        currency: String,
    },
    /// `VerifiedPayTrigger` hold duration below 800ms minimum.
    PayHoldDurationTooShort {
        hold_duration_ms: u16,
        min_ms: u16,
    },
    /// `VerifiedPayTrigger` missing required security/attestation field.
    PayMissingRequiredField {
        field: &'static str,
    },
    /// `VerifiedPayTrigger` amount must be strictly positive.
    PayInvalidAmount {
        amount_minor: i64,
    },
    /// `OptionSelector` must contain between 2 and 4 comparable options.
    OptionSelectorInvalidCount {
        count: usize,
    },
    /// `OptionSelector` option had an empty or duplicate id.
    OptionSelectorInvalidOptionId {
        option_id: String,
    },
    /// `OptionSelector` `selected_id` did not match any option.
    OptionSelectorUnknownSelectedId {
        selected_id: String,
    },
    /// `SplitAllocator` total cannot be negative.
    SplitNegativeTotal {
        total_minor: i64,
    },
    /// `SplitAllocator` must have at least one participant.
    SplitNoParticipants,
    /// `SplitAllocator` participant share cannot be negative.
    SplitNegativeShare {
        participant_id: String,
        share_minor: i64,
    },
    /// `SplitAllocator` sum of shares did not equal `total_minor` exactly.
    SplitSumMismatch {
        total_minor: i64,
        actual_sum: i128,
    },
    /// `SplitAllocator` locked/paid shares exceed `total_minor`.
    SplitFixedExceedsTotal {
        fixed_sum: i128,
        total_minor: i64,
    },
    /// `SplitAllocator` target participant was not found.
    SplitParticipantNotFound {
        participant_id: String,
    },
    /// `SplitAllocator` participant has already paid and cannot be modified.
    SplitParticipantAlreadyPaid {
        participant_id: String,
    },
    /// `SplitAllocator` had no remaining adjustable participants to absorb delta.
    SplitNoAdjustableParticipants {
        unallocated_minor: i128,
    },
    /// Percentage field exceeded 100%.
    ProgressOutOfRange {
        progress_pct: u8,
    },
    /// Spatial coordinate out of valid WGS84 bounds or non-finite.
    InvalidGeoCoordinate {
        lat_bits: u64,
        lng_bits: u64,
    },
    /// Spatial zoom non-finite or non-positive.
    InvalidMapZoom,
    /// Monetary field was negative where non-negative is required.
    NegativeMonetaryAmount {
        field: &'static str,
        amount_minor: i64,
    },
    /// `CardPatch` targeted a different card id.
    PatchCardIdMismatch {
        expected: u64,
        actual: u64,
    },
    /// `CardPatch` targeted a stale or mismatched revision.
    PatchRevisionMismatch {
        expected: u32,
        actual: u32,
    },
    /// `CardPatch` node index was out of range.
    PatchIndexOutOfBounds {
        index: usize,
        len: usize,
    },
    /// Required text field in a primitive was empty or whitespace-only.
    MissingRequiredField {
        primitive: &'static str,
        field: &'static str,
    },
    /// Percentage field exceeded 100%.
    PercentageOutOfRange {
        field: &'static str,
        value: u8,
    },
    /// Weather daily forecast had `low_c > high_c`.
    InvalidTemperatureRange {
        low_c: i16,
        high_c: i16,
    },
    /// `CalculatorCard` slider had invalid bounds, non-finite value, non-positive step, or duplicate/empty id.
    InvalidCalcSlider {
        slider_id: String,
        reason: &'static str,
    },
    /// `QuizCard` must contain at least one question.
    QuizEmptyQuestions,
    /// `QuizCard` question had invalid id, prompt, options, or `correct_option_id`.
    QuizInvalidQuestion {
        question_id: String,
        reason: &'static str,
    },
    /// `DataTable` must declare at least one column header.
    DataTableEmptyColumns,
    /// `DataTable` row width did not match column header count.
    DataTableRowWidthMismatch {
        row_index: usize,
        expected: usize,
        actual: usize,
    },
    /// `DataTable` `highlight_row` exceeded available rows.
    DataTableHighlightOutOfBounds {
        index: u16,
        row_count: usize,
    },
    /// `PermissionGateCard` `current_autonomy_level` must be in `0..=3`.
    PermissionInvalidAutonomyLevel {
        level: u8,
    },
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCardTitle => write!(f, "card title must not be empty"),
            Self::MissingMasterCardKind => {
                write!(f, "MasterDeck card must specify master_kind")
            }
            Self::InvalidCurrency { currency } => {
                write!(
                    f,
                    "invalid ISO-4217 3-char uppercase currency code: '{currency}'"
                )
            }
            Self::PayHoldDurationTooShort {
                hold_duration_ms,
                min_ms,
            } => write!(
                f,
                "VerifiedPayTrigger hold_duration_ms {hold_duration_ms} is below minimum {min_ms}ms"
            ),
            Self::PayMissingRequiredField { field } => {
                write!(f, "VerifiedPayTrigger required field '{field}' must be non-empty")
            }
            Self::PayInvalidAmount { amount_minor } => {
                write!(
                    f,
                    "VerifiedPayTrigger amount_minor ({amount_minor}) must be > 0"
                )
            }
            Self::OptionSelectorInvalidCount { count } => {
                write!(f, "OptionSelector must have 2..=4 options, got {count}")
            }
            Self::OptionSelectorInvalidOptionId { option_id } => {
                write!(
                    f,
                    "OptionSelector option id '{option_id}' is empty or duplicated"
                )
            }
            Self::OptionSelectorUnknownSelectedId { selected_id } => {
                write!(
                    f,
                    "OptionSelector selected_id '{selected_id}' does not match any option"
                )
            }
            Self::SplitNegativeTotal { total_minor } => {
                write!(f, "SplitAllocator total_minor ({total_minor}) must be >= 0")
            }
            Self::SplitNoParticipants => {
                write!(f, "SplitAllocator must contain at least one participant")
            }
            Self::SplitNegativeShare {
                participant_id,
                share_minor,
            } => write!(
                f,
                "SplitAllocator participant '{participant_id}' has negative share {share_minor}"
            ),
            Self::SplitSumMismatch {
                total_minor,
                actual_sum,
            } => write!(
                f,
                "SplitAllocator exact sum invariant violated: sum={actual_sum} != total={total_minor}"
            ),
            Self::SplitFixedExceedsTotal {
                fixed_sum,
                total_minor,
            } => write!(
                f,
                "SplitAllocator locked/paid sum ({fixed_sum}) exceeds total_minor ({total_minor})"
            ),
            Self::SplitParticipantNotFound { participant_id } => {
                write!(f, "SplitAllocator participant '{participant_id}' not found")
            }
            Self::SplitParticipantAlreadyPaid { participant_id } => {
                write!(
                    f,
                    "SplitAllocator participant '{participant_id}' has already paid"
                )
            }
            Self::SplitNoAdjustableParticipants { unallocated_minor } => write!(
                f,
                "SplitAllocator has no unlocked/unpaid participants to absorb {unallocated_minor} minor units"
            ),
            Self::ProgressOutOfRange { progress_pct } => {
                write!(f, "progress_pct ({progress_pct}) must be in 0..=100")
            }
            Self::InvalidGeoCoordinate { .. } => {
                write!(f, "geographic coordinates must be finite WGS84 degrees")
            }
            Self::InvalidMapZoom => write!(f, "SpatialMiniMap zoom must be finite and > 0"),
            Self::NegativeMonetaryAmount {
                field,
                amount_minor,
            } => write!(f, "monetary field '{field}' ({amount_minor}) must be >= 0"),
            Self::PatchCardIdMismatch { expected, actual } => {
                write!(f, "patch card_id mismatch: expected {expected}, got {actual}")
            }
            Self::PatchRevisionMismatch { expected, actual } => {
                write!(
                    f,
                    "patch target_revision mismatch: expected {expected}, got {actual}"
                )
            }
            Self::PatchIndexOutOfBounds { index, len } => {
                write!(f, "patch index {index} out of bounds for node list len {len}")
            }
            Self::MissingRequiredField { primitive, field } => {
                write!(f, "{primitive} required field '{field}' must be non-empty")
            }
            Self::PercentageOutOfRange { field, value } => {
                write!(f, "percentage field '{field}' ({value}) must be in 0..=100")
            }
            Self::InvalidTemperatureRange { low_c, high_c } => {
                write!(
                    f,
                    "WeatherWidget daily forecast low_c ({low_c}) exceeds high_c ({high_c})"
                )
            }
            Self::InvalidCalcSlider { slider_id, reason } => {
                write!(f, "CalculatorCard slider '{slider_id}' invalid: {reason}")
            }
            Self::QuizEmptyQuestions => {
                write!(f, "QuizCard must contain at least one question")
            }
            Self::QuizInvalidQuestion {
                question_id,
                reason,
            } => write!(f, "QuizCard question '{question_id}' invalid: {reason}"),
            Self::DataTableEmptyColumns => {
                write!(f, "DataTable must define at least one column")
            }
            Self::DataTableRowWidthMismatch {
                row_index,
                expected,
                actual,
            } => write!(
                f,
                "DataTable row {row_index} has {actual} cells, expected {expected}"
            ),
            Self::DataTableHighlightOutOfBounds { index, row_count } => write!(
                f,
                "DataTable highlight_row {index} out of bounds for {row_count} rows"
            ),
            Self::PermissionInvalidAutonomyLevel { level } => write!(
                f,
                "PermissionGateCard current_autonomy_level ({level}) must be in 0..=3"
            ),
        }
    }
}

impl core::error::Error for ValidationError {}

/// Stateless validator enforcing Liquid Cards OS structural, financial, and security invariants.
pub struct CardValidator;

impl CardValidator {
    /// Validates a complete [`CardSchema`] and every [`PrimitiveNode`] it contains.
    pub fn validate(card: &CardSchema) -> Result<(), ValidationError> {
        if card.title.trim().is_empty() {
            return Err(ValidationError::EmptyCardTitle);
        }
        if card.layer == CardLayer::MasterDeck && card.master_kind.is_none() {
            return Err(ValidationError::MissingMasterCardKind);
        }

        for node in &card.nodes {
            Self::validate_node(node)?;
        }

        Ok(())
    }

    /// Validates a single [`PrimitiveNode`].
    pub fn validate_node(node: &PrimitiveNode) -> Result<(), ValidationError> {
        match node {
            PrimitiveNode::SpatialMiniMap(map) => validate_spatial_map(map),
            PrimitiveNode::OptionSelector(selector) => validate_option_selector(selector),
            PrimitiveNode::SplitAllocator(split) => split.validate_exact_sum(),
            PrimitiveNode::VerifiedPayTrigger(pay) => validate_verified_pay_trigger(pay),
            PrimitiveNode::SubscriptionGuard(sub) => validate_subscription_guard(sub),
            PrimitiveNode::ProjectMicroAction(proj) => {
                if proj.progress_pct > 100 {
                    return Err(ValidationError::ProgressOutOfRange {
                        progress_pct: proj.progress_pct,
                    });
                }
                Ok(())
            }
            PrimitiveNode::PriceComparator(cmp) => validate_price_comparator(cmp),
            PrimitiveNode::QrPayBadge(qr) => validate_qr_pay_badge(qr),
            PrimitiveNode::ProgressSkeleton(skel) => {
                if skel.progress_pct > 100 {
                    return Err(ValidationError::ProgressOutOfRange {
                        progress_pct: skel.progress_pct,
                    });
                }
                Ok(())
            }
            PrimitiveNode::WeatherWidget(w) => validate_weather_widget(w),
            PrimitiveNode::CalculatorCard(c) => validate_calculator_card(c),
            PrimitiveNode::QuizCard(q) => validate_quiz_card(q),
            PrimitiveNode::KnowledgeCard(k) => validate_knowledge_card(k),
            PrimitiveNode::DataTable(t) => validate_data_table(t),
            PrimitiveNode::PermissionGateCard(p) => validate_permission_gate_card(p),
            PrimitiveNode::HeaderStat(_)
            | PrimitiveNode::TimeSlotPicker(_)
            | PrimitiveNode::TimelineStream(_)
            | PrimitiveNode::FilteredList(_)
            | PrimitiveNode::AlertBanner(_)
            | PrimitiveNode::ActionChipRow(_) => Ok(()),
        }
    }
}

fn validate_geo(lat: f64, lng: f64) -> Result<(), ValidationError> {
    if !lat.is_finite() || !lng.is_finite() || !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lng) {
        return Err(ValidationError::InvalidGeoCoordinate {
            lat_bits: lat.to_bits(),
            lng_bits: lng.to_bits(),
        });
    }
    Ok(())
}

fn validate_spatial_map(map: &SpatialMiniMap) -> Result<(), ValidationError> {
    validate_geo(map.center_lat, map.center_lng)?;
    if !map.zoom.is_finite() || map.zoom <= 0.0 {
        return Err(ValidationError::InvalidMapZoom);
    }
    for pt in &map.route_polyline {
        validate_geo(pt.lat, pt.lng)?;
    }
    for marker in &map.markers {
        validate_geo(marker.lat, marker.lng)?;
    }
    Ok(())
}

fn validate_option_selector(selector: &OptionSelector) -> Result<(), ValidationError> {
    let count = selector.options.len();
    if !(2..=4).contains(&count) {
        return Err(ValidationError::OptionSelectorInvalidCount { count });
    }

    let mut seen_ids: Vec<&str> = Vec::with_capacity(count);
    for opt in &selector.options {
        if opt.id.trim().is_empty() || seen_ids.contains(&opt.id.as_str()) {
            return Err(ValidationError::OptionSelectorInvalidOptionId {
                option_id: opt.id.clone(),
            });
        }
        seen_ids.push(&opt.id);

        if let Some(currency) = &opt.currency {
            if !is_valid_iso_currency(currency) {
                return Err(ValidationError::InvalidCurrency {
                    currency: currency.clone(),
                });
            }
        }
    }

    if let Some(selected) = &selector.selected_id {
        if !seen_ids.contains(&selected.as_str()) {
            return Err(ValidationError::OptionSelectorUnknownSelectedId {
                selected_id: selected.clone(),
            });
        }
    }

    Ok(())
}

fn validate_verified_pay_trigger(pay: &VerifiedPayTrigger) -> Result<(), ValidationError> {
    if pay.hold_duration_ms < MIN_VERIFIED_PAY_HOLD_MS {
        return Err(ValidationError::PayHoldDurationTooShort {
            hold_duration_ms: pay.hold_duration_ms,
            min_ms: MIN_VERIFIED_PAY_HOLD_MS,
        });
    }
    if pay.challenge_id.trim().is_empty() {
        return Err(ValidationError::PayMissingRequiredField {
            field: "challenge_id",
        });
    }
    if pay.merchant_id.trim().is_empty() {
        return Err(ValidationError::PayMissingRequiredField {
            field: "merchant_id",
        });
    }
    if pay.merchant_name.trim().is_empty() {
        return Err(ValidationError::PayMissingRequiredField {
            field: "merchant_name",
        });
    }
    if pay.nonce_hex.trim().is_empty() {
        return Err(ValidationError::PayMissingRequiredField { field: "nonce_hex" });
    }
    if pay.server_attestation_hex.trim().is_empty() {
        return Err(ValidationError::PayMissingRequiredField {
            field: "server_attestation_hex",
        });
    }
    if pay.rail.trim().is_empty() {
        return Err(ValidationError::PayMissingRequiredField { field: "rail" });
    }
    if pay.amount_minor <= 0 {
        return Err(ValidationError::PayInvalidAmount {
            amount_minor: pay.amount_minor,
        });
    }
    if !is_valid_iso_currency(&pay.currency) {
        return Err(ValidationError::InvalidCurrency {
            currency: pay.currency.clone(),
        });
    }
    Ok(())
}

fn validate_subscription_guard(sub: &SubscriptionGuard) -> Result<(), ValidationError> {
    if sub.amount_minor < 0 {
        return Err(ValidationError::NegativeMonetaryAmount {
            field: "SubscriptionGuard.amount_minor",
            amount_minor: sub.amount_minor,
        });
    }
    if let SubscriptionStatus::Capped { limit_minor } = sub.status {
        if limit_minor < 0 {
            return Err(ValidationError::NegativeMonetaryAmount {
                field: "SubscriptionStatus::Capped.limit_minor",
                amount_minor: limit_minor,
            });
        }
    }
    if !is_valid_iso_currency(&sub.currency) {
        return Err(ValidationError::InvalidCurrency {
            currency: sub.currency.clone(),
        });
    }
    Ok(())
}

fn validate_price_comparator(cmp: &PriceComparator) -> Result<(), ValidationError> {
    if cmp.store_price_minor < 0 {
        return Err(ValidationError::NegativeMonetaryAmount {
            field: "PriceComparator.store_price_minor",
            amount_minor: cmp.store_price_minor,
        });
    }
    if cmp.best_online_minor < 0 {
        return Err(ValidationError::NegativeMonetaryAmount {
            field: "PriceComparator.best_online_minor",
            amount_minor: cmp.best_online_minor,
        });
    }
    if !is_valid_iso_currency(&cmp.currency) {
        return Err(ValidationError::InvalidCurrency {
            currency: cmp.currency.clone(),
        });
    }
    for point in &cmp.price_history {
        if point.price_minor < 0 {
            return Err(ValidationError::NegativeMonetaryAmount {
                field: "PriceHistoryPoint.price_minor",
                amount_minor: point.price_minor,
            });
        }
    }
    Ok(())
}

fn validate_qr_pay_badge(qr: &QrPayBadge) -> Result<(), ValidationError> {
    if let Some(amount) = qr.amount_minor {
        if amount < 0 {
            return Err(ValidationError::NegativeMonetaryAmount {
                field: "QrPayBadge.amount_minor",
                amount_minor: amount,
            });
        }
    }
    if let Some(currency) = &qr.currency {
        if !is_valid_iso_currency(currency) {
            return Err(ValidationError::InvalidCurrency {
                currency: currency.clone(),
            });
        }
    }
    Ok(())
}

fn validate_weather_widget(w: &WeatherWidget) -> Result<(), ValidationError> {
    if w.city.trim().is_empty() {
        return Err(ValidationError::MissingRequiredField {
            primitive: "WeatherWidget",
            field: "city",
        });
    }
    if w.humidity_pct > 100 {
        return Err(ValidationError::PercentageOutOfRange {
            field: "WeatherWidget.humidity_pct",
            value: w.humidity_pct,
        });
    }
    for h in &w.hourly {
        if h.precip_pct > 100 {
            return Err(ValidationError::PercentageOutOfRange {
                field: "HourlyWeather.precip_pct",
                value: h.precip_pct,
            });
        }
    }
    for d in &w.daily {
        if d.precip_pct > 100 {
            return Err(ValidationError::PercentageOutOfRange {
                field: "DailyWeather.precip_pct",
                value: d.precip_pct,
            });
        }
        if d.low_c > d.high_c {
            return Err(ValidationError::InvalidTemperatureRange {
                low_c: d.low_c,
                high_c: d.high_c,
            });
        }
    }
    Ok(())
}

fn validate_calculator_card(c: &CalculatorCard) -> Result<(), ValidationError> {
    if c.title.trim().is_empty() {
        return Err(ValidationError::MissingRequiredField {
            primitive: "CalculatorCard",
            field: "title",
        });
    }
    if c.result_display.trim().is_empty() {
        return Err(ValidationError::MissingRequiredField {
            primitive: "CalculatorCard",
            field: "result_display",
        });
    }
    let mut seen_ids: Vec<&str> = Vec::with_capacity(c.sliders.len());
    for slider in &c.sliders {
        if slider.id.trim().is_empty() || seen_ids.contains(&slider.id.as_str()) {
            return Err(ValidationError::InvalidCalcSlider {
                slider_id: slider.id.clone(),
                reason: "slider id must be non-empty and unique",
            });
        }
        seen_ids.push(&slider.id);
        if !slider.value.is_finite()
            || !slider.min.is_finite()
            || !slider.max.is_finite()
            || !slider.step.is_finite()
        {
            return Err(ValidationError::InvalidCalcSlider {
                slider_id: slider.id.clone(),
                reason: "slider bounds, value, and step must be finite numbers",
            });
        }
        if slider.min > slider.max {
            return Err(ValidationError::InvalidCalcSlider {
                slider_id: slider.id.clone(),
                reason: "slider min must be <= max",
            });
        }
        if slider.step <= 0.0 {
            return Err(ValidationError::InvalidCalcSlider {
                slider_id: slider.id.clone(),
                reason: "slider step must be > 0",
            });
        }
        if slider.value < slider.min || slider.value > slider.max {
            return Err(ValidationError::InvalidCalcSlider {
                slider_id: slider.id.clone(),
                reason: "slider value must be within min..=max",
            });
        }
    }
    Ok(())
}

fn validate_quiz_card(q: &QuizCard) -> Result<(), ValidationError> {
    if q.topic.trim().is_empty() {
        return Err(ValidationError::MissingRequiredField {
            primitive: "QuizCard",
            field: "topic",
        });
    }
    if q.questions.is_empty() {
        return Err(ValidationError::QuizEmptyQuestions);
    }
    let mut seen_q_ids: Vec<&str> = Vec::with_capacity(q.questions.len());
    for question in &q.questions {
        if question.id.trim().is_empty() || seen_q_ids.contains(&question.id.as_str()) {
            return Err(ValidationError::QuizInvalidQuestion {
                question_id: question.id.clone(),
                reason: "question id must be non-empty and unique",
            });
        }
        seen_q_ids.push(&question.id);
        if question.prompt.trim().is_empty() {
            return Err(ValidationError::QuizInvalidQuestion {
                question_id: question.id.clone(),
                reason: "question prompt must be non-empty",
            });
        }
        if question.options.len() < 2 {
            return Err(ValidationError::QuizInvalidQuestion {
                question_id: question.id.clone(),
                reason: "question must have at least 2 options",
            });
        }
        let mut seen_opt_ids: Vec<&str> = Vec::with_capacity(question.options.len());
        for opt in &question.options {
            if opt.id.trim().is_empty() || seen_opt_ids.contains(&opt.id.as_str()) {
                return Err(ValidationError::QuizInvalidQuestion {
                    question_id: question.id.clone(),
                    reason: "option id must be non-empty and unique",
                });
            }
            seen_opt_ids.push(&opt.id);
        }
        if let Some(correct_id) = &question.correct_option_id {
            if !seen_opt_ids.contains(&correct_id.as_str()) {
                return Err(ValidationError::QuizInvalidQuestion {
                    question_id: question.id.clone(),
                    reason: "correct_option_id must match one of the question options",
                });
            }
        }
    }
    Ok(())
}

fn validate_knowledge_card(k: &KnowledgeCard) -> Result<(), ValidationError> {
    if k.entity_title.trim().is_empty() {
        return Err(ValidationError::MissingRequiredField {
            primitive: "KnowledgeCard",
            field: "entity_title",
        });
    }
    if k.summary.trim().is_empty() {
        return Err(ValidationError::MissingRequiredField {
            primitive: "KnowledgeCard",
            field: "summary",
        });
    }
    Ok(())
}

fn validate_data_table(t: &DataTable) -> Result<(), ValidationError> {
    if t.columns.is_empty() {
        return Err(ValidationError::DataTableEmptyColumns);
    }
    let expected = t.columns.len();
    for (row_index, row) in t.rows.iter().enumerate() {
        if row.len() != expected {
            return Err(ValidationError::DataTableRowWidthMismatch {
                row_index,
                expected,
                actual: row.len(),
            });
        }
    }
    if let Some(idx) = t.highlight_row {
        if usize::from(idx) >= t.rows.len() {
            return Err(ValidationError::DataTableHighlightOutOfBounds {
                index: idx,
                row_count: t.rows.len(),
            });
        }
    }
    Ok(())
}

fn validate_permission_gate_card(p: &PermissionGateCard) -> Result<(), ValidationError> {
    if p.request_id.trim().is_empty() {
        return Err(ValidationError::MissingRequiredField {
            primitive: "PermissionGateCard",
            field: "request_id",
        });
    }
    if p.domain.trim().is_empty() {
        return Err(ValidationError::MissingRequiredField {
            primitive: "PermissionGateCard",
            field: "domain",
        });
    }
    if p.app_name.trim().is_empty() {
        return Err(ValidationError::MissingRequiredField {
            primitive: "PermissionGateCard",
            field: "app_name",
        });
    }
    if p.action_title.trim().is_empty() {
        return Err(ValidationError::MissingRequiredField {
            primitive: "PermissionGateCard",
            field: "action_title",
        });
    }
    if p.reasoning.trim().is_empty() {
        return Err(ValidationError::MissingRequiredField {
            primitive: "PermissionGateCard",
            field: "reasoning",
        });
    }
    if p.risk_level.trim().is_empty() {
        return Err(ValidationError::MissingRequiredField {
            primitive: "PermissionGateCard",
            field: "risk_level",
        });
    }
    if p.status.trim().is_empty() {
        return Err(ValidationError::MissingRequiredField {
            primitive: "PermissionGateCard",
            field: "status",
        });
    }
    if p.action_command.trim().is_empty() {
        return Err(ValidationError::MissingRequiredField {
            primitive: "PermissionGateCard",
            field: "action_command",
        });
    }
    if p.current_autonomy_level > 3 {
        return Err(ValidationError::PermissionInvalidAutonomyLevel {
            level: p.current_autonomy_level,
        });
    }
    Ok(())
}
