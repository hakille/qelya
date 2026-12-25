//! The 21 Atomic Pre-Verified Primitives (`0x01..=0x15`) for Liquid Cards OS.

use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

use crate::schema::SemanticTone;
use crate::validation::{is_valid_iso_currency, ValidationError};

/// Strict enumeration of the 21 Atomic Pre-Verified Primitives (binary tags `0x01..=0x15`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PrimitiveNode {
    /// `0x01` Primary metric header with optional unit and delta badge.
    HeaderStat(HeaderStat),
    /// `0x02` Compact spatial mini-map with route polyline and POI markers.
    SpatialMiniMap(SpatialMiniMap),
    /// `0x03` 2..=4 comparable selectable options.
    OptionSelector(OptionSelector),
    /// `0x04` Cent-exact bill/expense split allocator with conservation proofs.
    SplitAllocator(SplitAllocator),
    /// `0x05` Interactive schedule time slot picker with margin & conflict badges.
    TimeSlotPicker(TimeSlotPicker),
    /// `0x06` LOCKED SYSTEM COMPONENT: attested press-and-hold payment trigger.
    VerifiedPayTrigger(VerifiedPayTrigger),
    /// `0x07` Recurring subscription monitor with virtual card cap/freeze controls.
    SubscriptionGuard(SubscriptionGuard),
    /// `0x08` Chronological timeline stream with live transit margins & delay actions.
    TimelineStream(TimelineStream),
    /// `0x09` Project card with progress percentage and next concrete micro-action.
    ProjectMicroAction(ProjectMicroAction),
    /// `0x0A` In-store vs online price comparator with price history and virtual card flag.
    PriceComparator(PriceComparator),
    /// `0x0B` Tag-filterable item list with compatibility indicator.
    FilteredList(FilteredList),
    /// `0x0C` QR / NFC payment or share badge.
    QrPayBadge(QrPayBadge),
    /// `0x0D` Semantic alert / notification banner with optional action intent.
    AlertBanner(AlertBanner),
    /// `0x0E` Progressive loading skeleton while streaming card materialization.
    ProgressSkeleton(ProgressSkeleton),
    /// `0x0F` Horizontal row of compact quick-action intent chips.
    ActionChipRow(ActionChipRow),
    /// `0x10` Rich weather widget with current metrics, hourly curve, and multi-day outlook.
    WeatherWidget(WeatherWidget),
    /// `0x11` Interactive calculator / simulation card with formula steps and live sliders.
    CalculatorCard(CalculatorCard),
    /// `0x12` Interactive quiz or guided decision questionnaire card.
    QuizCard(QuizCard),
    /// `0x13` Editorial knowledge / entity card with key facts, sections, and verified sources.
    KnowledgeCard(KnowledgeCard),
    /// `0x14` Structured tabular data comparison or timeline table.
    DataTable(DataTable),
    /// `0x15` Explainable AI autonomy & permission gate card for human-in-the-loop approval.
    PermissionGateCard(PermissionGateCard),
}

impl PrimitiveNode {
    /// Returns the canonical binary AST tag ID (`0x01..=0x15`) for this primitive.
    #[must_use]
    pub const fn tag(&self) -> u8 {
        match self {
            Self::HeaderStat(_) => 0x01,
            Self::SpatialMiniMap(_) => 0x02,
            Self::OptionSelector(_) => 0x03,
            Self::SplitAllocator(_) => 0x04,
            Self::TimeSlotPicker(_) => 0x05,
            Self::VerifiedPayTrigger(_) => 0x06,
            Self::SubscriptionGuard(_) => 0x07,
            Self::TimelineStream(_) => 0x08,
            Self::ProjectMicroAction(_) => 0x09,
            Self::PriceComparator(_) => 0x0A,
            Self::FilteredList(_) => 0x0B,
            Self::QrPayBadge(_) => 0x0C,
            Self::AlertBanner(_) => 0x0D,
            Self::ProgressSkeleton(_) => 0x0E,
            Self::ActionChipRow(_) => 0x0F,
            Self::WeatherWidget(_) => 0x10,
            Self::CalculatorCard(_) => 0x11,
            Self::QuizCard(_) => 0x12,
            Self::KnowledgeCard(_) => 0x13,
            Self::DataTable(_) => 0x14,
            Self::PermissionGateCard(_) => 0x15,
        }
    }

    /// Returns the human-readable primitive name.
    #[must_use]
    pub const fn kind_name(&self) -> &'static str {
        match self {
            Self::HeaderStat(_) => "HeaderStat",
            Self::SpatialMiniMap(_) => "SpatialMiniMap",
            Self::OptionSelector(_) => "OptionSelector",
            Self::SplitAllocator(_) => "SplitAllocator",
            Self::TimeSlotPicker(_) => "TimeSlotPicker",
            Self::VerifiedPayTrigger(_) => "VerifiedPayTrigger",
            Self::SubscriptionGuard(_) => "SubscriptionGuard",
            Self::TimelineStream(_) => "TimelineStream",
            Self::ProjectMicroAction(_) => "ProjectMicroAction",
            Self::PriceComparator(_) => "PriceComparator",
            Self::FilteredList(_) => "FilteredList",
            Self::QrPayBadge(_) => "QrPayBadge",
            Self::AlertBanner(_) => "AlertBanner",
            Self::ProgressSkeleton(_) => "ProgressSkeleton",
            Self::ActionChipRow(_) => "ActionChipRow",
            Self::WeatherWidget(_) => "WeatherWidget",
            Self::CalculatorCard(_) => "CalculatorCard",
            Self::QuizCard(_) => "QuizCard",
            Self::KnowledgeCard(_) => "KnowledgeCard",
            Self::DataTable(_) => "DataTable",
            Self::PermissionGateCard(_) => "PermissionGateCard",
        }
    }
}

/// `0x01` Primary KPI / header statistic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeaderStat {
    pub title: String,
    pub value: String,
    pub unit: Option<String>,
    pub delta_badge: Option<String>,
    pub tone: SemanticTone,
}

/// Geographic coordinate pair in WGS84 decimal degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GeoPoint {
    pub lat: f64,
    pub lng: f64,
}

/// Marker rendered inside a [`SpatialMiniMap`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapMarker {
    pub id: String,
    pub label: String,
    pub lat: f64,
    pub lng: f64,
    pub eta_min: Option<u16>,
    pub price_label: Option<String>,
    pub highlight: bool,
}

/// `0x02` Spatial mini-map with route polyline and markers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpatialMiniMap {
    pub center_lat: f64,
    pub center_lng: f64,
    pub zoom: f32,
    pub route_polyline: Vec<GeoPoint>,
    pub markers: Vec<MapMarker>,
}

/// Single option item inside an [`OptionSelector`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectableOption {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub badge: Option<String>,
    pub metric: Option<String>,
    pub price_minor: Option<i64>,
    pub currency: Option<String>,
}

/// `0x03` 2..=4 comparable options selector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptionSelector {
    pub prompt: String,
    pub selected_id: Option<String>,
    pub options: Vec<SelectableOption>,
}

/// Single participant row inside a [`SplitAllocator`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitParticipant {
    pub id: String,
    pub name: String,
    pub share_minor: i64,
    pub locked: bool,
    pub paid: bool,
}

/// `0x04` Cent-exact split allocator guaranteeing `sum(participants.share_minor) == total_minor`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitAllocator {
    pub total_minor: i64,
    pub currency: String,
    pub participants: Vec<SplitParticipant>,
}

impl SplitAllocator {
    /// Verifies exact cent-level conservation:
    /// - `total_minor >= 0`
    /// - valid 3-char ISO currency
    /// - at least one participant with non-negative shares
    /// - checked sum of all `share_minor` equals `total_minor` exactly.
    pub fn validate_exact_sum(&self) -> Result<(), ValidationError> {
        if self.total_minor < 0 {
            return Err(ValidationError::SplitNegativeTotal {
                total_minor: self.total_minor,
            });
        }
        if !is_valid_iso_currency(&self.currency) {
            return Err(ValidationError::InvalidCurrency {
                currency: self.currency.clone(),
            });
        }
        if self.participants.is_empty() {
            return Err(ValidationError::SplitNoParticipants);
        }

        let mut sum: i128 = 0;
        for participant in &self.participants {
            if participant.share_minor < 0 {
                return Err(ValidationError::SplitNegativeShare {
                    participant_id: participant.id.clone(),
                    share_minor: participant.share_minor,
                });
            }
            sum += i128::from(participant.share_minor);
        }

        if sum != i128::from(self.total_minor) {
            return Err(ValidationError::SplitSumMismatch {
                total_minor: self.total_minor,
                actual_sum: sum,
            });
        }

        Ok(())
    }

    /// Rebalances all unlocked, unpaid participants equally while keeping locked/paid shares fixed.
    ///
    /// Remainder cents are distributed deterministically (+1 minor unit to the first `rem`
    /// adjustable participants) so that `validate_exact_sum()` ALWAYS succeeds afterward.
    pub fn rebalance_equal(&mut self) -> Result<(), ValidationError> {
        if self.total_minor < 0 {
            return Err(ValidationError::SplitNegativeTotal {
                total_minor: self.total_minor,
            });
        }
        if !is_valid_iso_currency(&self.currency) {
            return Err(ValidationError::InvalidCurrency {
                currency: self.currency.clone(),
            });
        }
        if self.participants.is_empty() {
            return Err(ValidationError::SplitNoParticipants);
        }

        let mut fixed_sum: i128 = 0;
        let mut adjustable_indices = Vec::new();
        for (idx, p) in self.participants.iter().enumerate() {
            if p.locked || p.paid {
                if p.share_minor < 0 {
                    return Err(ValidationError::SplitNegativeShare {
                        participant_id: p.id.clone(),
                        share_minor: p.share_minor,
                    });
                }
                fixed_sum += i128::from(p.share_minor);
            } else {
                adjustable_indices.push(idx);
            }
        }

        let total = i128::from(self.total_minor);
        if fixed_sum > total {
            return Err(ValidationError::SplitFixedExceedsTotal {
                fixed_sum,
                total_minor: self.total_minor,
            });
        }

        let remaining = total - fixed_sum;
        if adjustable_indices.is_empty() {
            if remaining == 0 {
                return Ok(());
            }
            return Err(ValidationError::SplitSumMismatch {
                total_minor: self.total_minor,
                actual_sum: fixed_sum,
            });
        }

        distribute_exact_remainder(&mut self.participants, &adjustable_indices, remaining);
        self.validate_exact_sum()
    }

    /// Updates a specific participant's share to `new_share_minor`, marks them `locked`,
    /// and rebalances all other unlocked, unpaid participants to preserve exact cent conservation.
    pub fn update_participant_share(
        &mut self,
        participant_id: &str,
        new_share_minor: i64,
    ) -> Result<(), ValidationError> {
        if self.total_minor < 0 {
            return Err(ValidationError::SplitNegativeTotal {
                total_minor: self.total_minor,
            });
        }
        if !is_valid_iso_currency(&self.currency) {
            return Err(ValidationError::InvalidCurrency {
                currency: self.currency.clone(),
            });
        }
        if new_share_minor < 0 {
            return Err(ValidationError::SplitNegativeShare {
                participant_id: String::from(participant_id),
                share_minor: new_share_minor,
            });
        }

        let Some(target_idx) = self.participants.iter().position(|p| p.id == participant_id) else {
            return Err(ValidationError::SplitParticipantNotFound {
                participant_id: String::from(participant_id),
            });
        };

        if self.participants[target_idx].paid {
            return Err(ValidationError::SplitParticipantAlreadyPaid {
                participant_id: String::from(participant_id),
            });
        }

        let mut other_fixed_sum: i128 = 0;
        let mut other_adjustable = Vec::new();
        for (idx, p) in self.participants.iter().enumerate() {
            if idx == target_idx {
                continue;
            }
            if p.locked || p.paid {
                if p.share_minor < 0 {
                    return Err(ValidationError::SplitNegativeShare {
                        participant_id: p.id.clone(),
                        share_minor: p.share_minor,
                    });
                }
                other_fixed_sum += i128::from(p.share_minor);
            } else {
                other_adjustable.push(idx);
            }
        }

        let total = i128::from(self.total_minor);
        let target_fixed = other_fixed_sum + i128::from(new_share_minor);
        if target_fixed > total {
            return Err(ValidationError::SplitFixedExceedsTotal {
                fixed_sum: target_fixed,
                total_minor: self.total_minor,
            });
        }

        let remaining = total - target_fixed;
        if other_adjustable.is_empty() {
            if remaining != 0 {
                return Err(ValidationError::SplitNoAdjustableParticipants {
                    unallocated_minor: remaining,
                });
            }
            self.participants[target_idx].share_minor = new_share_minor;
            self.participants[target_idx].locked = true;
            return self.validate_exact_sum();
        }

        self.participants[target_idx].share_minor = new_share_minor;
        self.participants[target_idx].locked = true;
        distribute_exact_remainder(&mut self.participants, &other_adjustable, remaining);
        self.validate_exact_sum()
    }
}

/// Distributes `remaining >= 0` across `indices` (`!indices.is_empty()`) with exact cent conservation.
fn distribute_exact_remainder(
    participants: &mut [SplitParticipant],
    indices: &[usize],
    remaining: i128,
) {
    let count = indices.len() as i128;
    let base = remaining / count;
    let rem = remaining % count;
    for (pos, &idx) in indices.iter().enumerate() {
        let bonus = if (pos as i128) < rem { 1 } else { 0 };
        participants[idx].share_minor = (base + bonus) as i64;
    }
}

/// Single slot entry inside [`TimeSlotPicker`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeSlot {
    pub id: String,
    pub time_label: String,
    pub margin_label: Option<String>,
    pub conflict: bool,
    pub recommended: bool,
}

/// `0x05` Interactive time slot picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeSlotPicker {
    pub date_label: String,
    pub selected_slot_id: Option<String>,
    pub slots: Vec<TimeSlot>,
}

/// Minimum press-and-hold confirmation duration in milliseconds for [`VerifiedPayTrigger`].
pub const MIN_VERIFIED_PAY_HOLD_MS: u16 = 800;

/// `0x06` LOCKED SYSTEM COMPONENT: cryptographically attested payment trigger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiedPayTrigger {
    pub challenge_id: String,
    pub merchant_id: String,
    pub merchant_name: String,
    pub amount_minor: i64,
    pub currency: String,
    pub nonce_hex: String,
    pub expires_at_epoch: i64,
    pub server_attestation_hex: String,
    pub hold_duration_ms: u16,
    pub rail: String,
}

/// Status of a monitored recurring subscription in [`SubscriptionGuard`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubscriptionStatus {
    /// Subscription is active without an explicit spending cap (`0x01`).
    Active,
    /// Subscription is active with a virtual-card spending ceiling (`0x02`).
    Capped { limit_minor: i64 },
    /// Virtual card for this subscription is frozen (`0x03`).
    Frozen,
}

impl SubscriptionStatus {
    #[must_use]
    pub const fn tag(&self) -> u8 {
        match self {
            Self::Active => 0x01,
            Self::Capped { .. } => 0x02,
            Self::Frozen => 0x03,
        }
    }
}

/// `0x07` Subscription guard with virtual card controls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubscriptionGuard {
    pub subscription_id: String,
    pub merchant_name: String,
    pub category: String,
    pub amount_minor: i64,
    pub currency: String,
    pub renewal_date: String,
    pub virtual_card_last4: String,
    pub status: SubscriptionStatus,
}

/// Lifecycle status of an event in [`TimelineStream`].
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TimelineEventStatus {
    Upcoming = 0x01,
    InProgress = 0x02,
    Delayed = 0x03,
    Completed = 0x04,
    Cancelled = 0x05,
}

impl TimelineEventStatus {
    #[must_use]
    pub const fn to_tag(self) -> u8 {
        self as u8
    }

    pub const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            0x01 => Some(Self::Upcoming),
            0x02 => Some(Self::InProgress),
            0x03 => Some(Self::Delayed),
            0x04 => Some(Self::Completed),
            0x05 => Some(Self::Cancelled),
            _ => None,
        }
    }
}

/// Single event entry inside [`TimelineStream`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub id: String,
    pub time_label: String,
    pub title: String,
    pub location: Option<String>,
    pub transit_margin_min: Option<i16>,
    pub status: TimelineEventStatus,
    pub corrective_action: Option<String>,
}

/// `0x08` Chronological timeline stream with transit margin telemetry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineStream {
    pub current_time_label: String,
    pub delay_alert: Option<String>,
    pub events: Vec<TimelineEvent>,
}

/// `0x09` Project progress and concrete micro-action item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectMicroAction {
    pub project_id: String,
    pub title: String,
    pub category: String,
    pub progress_pct: u8,
    pub next_action: String,
    pub due_hint: Option<String>,
    pub completed: bool,
}

/// Historical price data point inside [`PriceComparator`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriceHistoryPoint {
    pub date_label: String,
    pub price_minor: i64,
}

/// `0x0A` Retail vs online price comparator with history and virtual card readiness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriceComparator {
    pub product_name: String,
    pub store_price_minor: i64,
    pub best_online_minor: i64,
    pub currency: String,
    pub merchant_online: String,
    pub price_history: Vec<PriceHistoryPoint>,
    pub single_use_card_ready: bool,
}

/// Single item row inside [`FilteredList`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilteredListItem {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub price_label: Option<String>,
    pub tags: Vec<String>,
    pub compatible: bool,
}

/// `0x0B` Filterable item list with compatibility badges.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilteredList {
    pub heading: String,
    pub filter_tags: Vec<String>,
    pub items: Vec<FilteredListItem>,
}

/// `0x0C` QR / NFC payment or share badge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QrPayBadge {
    pub label: String,
    pub payload: String,
    pub share_url: Option<String>,
    pub nfc_ready: bool,
    pub amount_minor: Option<i64>,
    pub currency: Option<String>,
}

/// `0x0D` Semantic alert banner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertBanner {
    pub tone: SemanticTone,
    pub title: String,
    pub message: String,
    pub action_label: Option<String>,
    pub action_intent: Option<String>,
}

/// `0x0E` Streaming materialization progress skeleton.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgressSkeleton {
    pub stage_label: String,
    pub progress_pct: u8,
    pub estimated_ms: Option<u32>,
}

/// Single quick-action chip inside [`ActionChipRow`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionChip {
    pub id: String,
    pub label: String,
    pub intent_command: String,
    pub tone: SemanticTone,
}

/// `0x0F` Row of quick-action intent chips.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionChipRow {
    pub chips: Vec<ActionChip>,
}

/// Hourly forecast entry inside [`WeatherWidget`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HourlyWeather {
    pub hour: String,
    pub temp_c: i16,
    pub precip_pct: u8,
}

/// Daily forecast entry inside [`WeatherWidget`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyWeather {
    pub day: String,
    pub icon_kind: String,
    pub low_c: i16,
    pub high_c: i16,
    pub precip_pct: u8,
}

/// `0x10` Rich weather widget with live conditions, hourly curve, and multi-day forecast.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeatherWidget {
    pub city: String,
    pub country: String,
    pub condition: String,
    pub icon_kind: String,
    pub temp_c: i16,
    pub feels_like_c: i16,
    pub humidity_pct: u8,
    pub wind_kmh: u16,
    pub uv_index: u8,
    pub advice: String,
    pub hourly: Vec<HourlyWeather>,
    pub daily: Vec<DailyWeather>,
}

/// Interactive parameter slider inside [`CalculatorCard`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalcSlider {
    pub id: String,
    pub label: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub unit: String,
}

/// `0x11` Interactive calculator & simulation card with step-by-step formula breakdown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalculatorCard {
    pub title: String,
    pub expression: String,
    pub result_display: String,
    pub unit: Option<String>,
    pub mode: String,
    pub formula_steps: Vec<String>,
    pub sliders: Vec<CalcSlider>,
}

/// Single selectable option inside [`QuizQuestion`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizOption {
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
}

/// Single question inside [`QuizCard`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizQuestion {
    pub id: String,
    pub prompt: String,
    pub options: Vec<QuizOption>,
    pub correct_option_id: Option<String>,
    pub explanation: String,
}

/// `0x12` Interactive quiz or guided assessment card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizCard {
    pub topic: String,
    pub mode: String,
    pub intro: String,
    pub questions: Vec<QuizQuestion>,
}

/// Key-value fact chip inside [`KnowledgeCard`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyFact {
    pub label: String,
    pub value: String,
}

/// Editorial section inside [`KnowledgeCard`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeSection {
    pub heading: String,
    pub body: String,
}

/// Verified reference source inside [`KnowledgeCard`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeSource {
    pub title: String,
    pub domain: String,
}

/// `0x13` Editorial knowledge / entity card with structured facts, sections, and sources.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeCard {
    pub entity_title: String,
    pub category_badge: String,
    pub subtitle: String,
    pub summary: String,
    pub image_key: Option<String>,
    pub key_facts: Vec<KeyFact>,
    pub sections: Vec<KnowledgeSection>,
    pub sources: Vec<KnowledgeSource>,
}

/// `0x14` Structured tabular data comparison or timeline table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataTable {
    pub caption: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub highlight_row: Option<u16>,
}

/// `0x15` Explainable AI autonomy & permission gate card for human-in-the-loop approval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionGateCard {
    pub request_id: String,
    pub domain: String,
    pub app_name: String,
    pub action_title: String,
    pub reasoning: String,
    pub impact_summary: String,
    pub risk_level: String,
    pub reversible: bool,
    pub data_accessed: Vec<String>,
    pub current_autonomy_level: u8,
    pub status: String,
    pub action_command: String,
}
