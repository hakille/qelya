//! Wire-exact DTO layer matching `apps/liquid-os-web/src/lib/types.ts` and `api.ts` 100% verbatim.

use lcbp_protocol::{inspect_frame_header, AUTH_TAG_LEN};
use liquid_ai_router::RoutingTier;
use liquid_auth::{AuthResult, PasskeyRecord, SessionRecord, UserProfile};
use liquid_core::UserPreferences;
use liquid_ledger::{
    JournalEntry, SingleUseVirtualCard, SubscriptionRecord, TrialBalanceReport, VirtualCardStatus,
};
use liquid_mcp::{MarketAsset, McpServerInfo, NewsItem};
use liquid_primitives::{CardPatch, CardSchema, ProjectMicroAction, TimelineEvent};
use liquid_proactive::{
    AuditLogEntry, AutonomyPolicy, EvaluationOutcome, PermissionDecision, PermissionRequest,
    PermissionResolution, ProactiveGoal, ProactivePulse, ProactiveRoutine,
};
use liquid_wasm_sandbox::PluginExecutionResult;
use serde::{Deserialize, Serialize};

use crate::error::GatewayError;
use crate::storage::NoteRecord;

// ============================================================================
// Master Deck DTOs
// ============================================================================

/// Subscription virtual card status formatted to match `NormalizedSubscriptionStatus` (`type` tag).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SubscriptionStatusDto {
    Active,
    Frozen,
    Capped { limit_minor: i64 },
}

impl From<&VirtualCardStatus> for SubscriptionStatusDto {
    fn from(value: &VirtualCardStatus) -> Self {
        match value {
            VirtualCardStatus::Active => Self::Active,
            VirtualCardStatus::Frozen => Self::Frozen,
            VirtualCardStatus::Capped { limit_minor } => Self::Capped {
                limit_minor: *limit_minor,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubscriptionItemDto {
    pub id: String,
    pub merchant_id: String,
    pub merchant_name: String,
    pub category: String,
    pub amount_minor: i64,
    pub currency: String,
    pub renewal_date: String,
    pub virtual_card_last4: String,
    pub status: SubscriptionStatusDto,
}

impl From<&SubscriptionRecord> for SubscriptionItemDto {
    fn from(rec: &SubscriptionRecord) -> Self {
        Self {
            id: rec.id.clone(),
            merchant_id: rec.merchant_id.clone(),
            merchant_name: rec.merchant_name.clone(),
            category: rec.category.clone(),
            amount_minor: rec.amount_minor,
            currency: rec.currency.clone(),
            renewal_date: rec.renewal_date.clone(),
            virtual_card_last4: rec.virtual_card_last4.clone(),
            status: SubscriptionStatusDto::from(&rec.status),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentTransactionDto {
    pub id: String,
    pub merchant_name: String,
    pub amount_minor: i64,
    pub currency: String,
    pub timestamp: String,
    pub category: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultPayDataDto {
    pub checking_minor: i64,
    pub vault_reserved_minor: i64,
    pub remaining_to_live_minor: i64,
    pub currency: String,
    pub subscriptions: Vec<SubscriptionItemDto>,
    pub recent_transactions: Vec<RecentTransactionDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivingTimelineDataDto {
    pub current_time_label: String,
    pub delay_alert: Option<String>,
    pub events: Vec<TimelineEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionDeckDataDto {
    pub projects: Vec<ProjectMicroAction>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransitNearbyDto {
    pub line: String,
    pub station: String,
    pub eta_min: u16,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReturnRouteDto {
    pub destination: String,
    pub eta_min: u16,
    pub mode: String,
    pub points: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RadarMerchantDto {
    pub service_id: String,
    pub name: String,
    pub category: String,
    pub walk_min: u16,
    pub lat: f64,
    pub lng: f64,
    pub price_hint: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpatialRadarDataDto {
    pub center_lat: f64,
    pub center_lng: f64,
    pub transit_nearby: Vec<TransitNearbyDto>,
    pub return_route: ReturnRouteDto,
    pub merchants: Vec<RadarMerchantDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MasterDeckStateDto {
    pub vault_pay: VaultPayDataDto,
    pub living_timeline: LivingTimelineDataDto,
    pub execution_deck: ExecutionDeckDataDto,
    pub spatial_radar: SpatialRadarDataDto,
}

// ============================================================================
// LCBP & Wasm Telemetry DTOs
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LcbpHeaderDto {
    pub magic: String,
    pub version: String,
    pub frame_type: String,
    pub card_id: u64,
    pub payload_len: usize,
    pub auth_tag_hex: String,
}

impl LcbpHeaderDto {
    /// Extracts a verified header summary + detached 16-byte AuthTag hex from raw LCBP v0.1 bytes.
    pub fn from_wire_bytes(wire_bytes: &[u8]) -> Result<Self, GatewayError> {
        let header = inspect_frame_header(wire_bytes)?;
        let tag_start = wire_bytes.len().saturating_sub(AUTH_TAG_LEN);
        let auth_tag_hex = hex::encode(&wire_bytes[tag_start..]);
        Ok(Self {
            magic: format!("0x{:02X}", header.magic),
            version: format!("0x{:02X}", header.version),
            frame_type: header.frame_type.as_str().to_string(),
            card_id: header.card_id,
            payload_len: header.payload_len,
            auth_tag_hex,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WasmTelemetryDto {
    pub service_id: String,
    pub fuel_consumed: u64,
    pub fuel_budget: u64,
    pub duration_us: u64,
    pub egress_checks: Vec<String>,
}

impl WasmTelemetryDto {
    /// Aggregates one or more Wasmtime plugin executions into a single frontend telemetry view.
    #[must_use]
    pub fn from_executions(execs: &[PluginExecutionResult]) -> Option<Self> {
        let first = execs.first()?;
        let mut fuel_consumed: u64 = 0;
        let mut fuel_budget: u64 = 0;
        let mut duration_us: u64 = 0;
        let mut egress_checks = Vec::new();
        for ex in execs {
            fuel_consumed = fuel_consumed.saturating_add(ex.fuel_consumed);
            fuel_budget = fuel_budget.max(ex.fuel_budget);
            duration_us = duration_us.saturating_add(ex.duration_us);
            for (host, allowed) in &ex.egress_checks {
                let entry = if *allowed {
                    format!("ALLOW {host}")
                } else {
                    format!("DENY {host}")
                };
                if !egress_checks.contains(&entry) {
                    egress_checks.push(entry);
                }
            }
        }
        Some(Self {
            service_id: first.service_id.clone(),
            fuel_consumed,
            fuel_budget,
            duration_us,
            egress_checks,
        })
    }
}

#[must_use]
pub fn format_tier_label(tier: RoutingTier) -> String {
    match tier {
        RoutingTier::Tier0Reflex => "Tier 0 • Réflexe Local".to_string(),
        RoutingTier::Tier1FastStructuring => "Tier 1 • Wasmtime + Ledger".to_string(),
        RoutingTier::Tier2VisionMultimodal => "Tier 2 • L’Œil Vision".to_string(),
        RoutingTier::Tier3ExternalLlm => "Tier 3 • Cloud LLM".to_string(),
    }
}

// ============================================================================
// REST Endpoint Request & Response Contracts
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatewayMetricsSnapshot {
    pub avg_tier0_ms: f64,
    pub avg_tier1_ms: f64,
    pub avg_tier2_ms: f64,
    pub total_frames_sent: u64,
    pub total_fuel_consumed: u64,
    pub total_requests: u64,
    pub total_payments_settled: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubsystemHealthDto {
    pub ledger: String,
    pub auth: String,
    pub ai_router: String,
    pub mcp_hub: String,
    pub proactive: String,
    pub storage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
    pub protocol: String,
    pub version: String,
    pub llm_provider: String,
    pub http_port: u16,
    pub quic_port: u16,
    pub ledger_balanced: bool,
    pub uptime_seconds: u64,
    pub active_sessions: usize,
    pub active_ws_connections: u64,
    pub storage_backend: String,
    pub subsystems: SubsystemHealthDto,
    pub metrics: GatewayMetricsSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapResponse {
    pub session_key_hex: String,
    pub device_pubkey_hex: String,
    pub user_preferences: UserPreferences,
    pub master_deck: MasterDeckStateDto,
    pub lsm_services: Vec<serde_json::Value>,
    pub metrics: GatewayMetricsSnapshot,
    pub auth_profile: AuthStatusResponse,
    pub mcp_servers: Vec<McpServerInfo>,
    pub proactive_pulses: Vec<ProactivePulse>,
    pub proactive_goals: Vec<ProactiveGoal>,
    pub proactive_routines: Vec<ProactiveRoutine>,
    pub autonomy_policy: AutonomyPolicy,
    pub pending_permissions: Vec<PermissionRequest>,
    pub ai_audit_log: Vec<AuditLogEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IntentRequest {
    pub input: String,
    #[serde(default)]
    pub active_card_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentResponse {
    pub card: CardSchema,
    pub tier: String,
    pub latency_ms: f64,
    pub lcbp_frame_hex: String,
    pub lcbp_header: LcbpHeaderDto,
    pub lcbp_size_bytes: usize,
    pub json_size_bytes: usize,
    pub wasm_telemetry: Option<WasmTelemetryDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_directive: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_meta: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MutateRequest {
    pub card_id: u64,
    pub voice_command: String,
    #[serde(default)]
    pub current_card: Option<CardSchema>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MutateResponse {
    pub card: CardSchema,
    pub patch: CardPatch,
    pub latency_ms: f64,
    pub lcbp_frame_hex: String,
    pub lcbp_header: LcbpHeaderDto,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VisionRequest {
    pub scene: String,
    #[serde(default, alias = "note")]
    pub image_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisionStageFrameDto {
    pub stage_ms: u32,
    pub frame_type: String,
    pub lcbp_frame_hex: String,
    pub lcbp_header: LcbpHeaderDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisionResponse {
    pub frames: Vec<VisionStageFrameDto>,
    pub card: CardSchema,
    pub latency_ms: f64,
    pub wasm_telemetry: Option<WasmTelemetryDto>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PayExecuteRequest {
    pub challenge_id: String,
    pub idempotency_key: String,
    #[serde(default)]
    pub hold_duration_ms: Option<u64>,
    #[serde(default)]
    pub signature_hex: Option<String>,
    #[serde(default)]
    pub device_pubkey_hex: Option<String>,
    #[serde(default)]
    pub user_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaymentReceiptDto {
    pub receipt_id: String,
    pub challenge_id: String,
    pub merchant_name: String,
    pub amount_minor: i64,
    pub currency: String,
    pub signature_hex: String,
    pub device_pubkey_hex: String,
    pub settled_at: String,
    pub journal_entry_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayExecuteResponse {
    pub receipt: PaymentReceiptDto,
    pub master_deck: MasterDeckStateDto,
    pub journal_entry: JournalEntry,
    pub lcbp_close_frame_hex: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SubscriptionControlRequest {
    pub status: String,
    #[serde(default)]
    pub limit_minor: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscriptionControlResponse {
    pub subscription: SubscriptionItemDto,
    pub master_deck: MasterDeckStateDto,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SingleUseCardRequest {
    pub merchant_name: String,
    pub exact_amount_minor: i64,
    #[serde(default = "default_currency")]
    pub currency: String,
}

fn default_currency() -> String {
    "EUR".to_string()
}

/// Frontend expects `masked_pan` (not `masked_number`) and string `status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SingleUseVirtualCardDto {
    pub card_id: String,
    pub merchant_name: String,
    pub masked_pan: String,
    pub cvv: String,
    pub expiry: String,
    pub exact_amount_minor: i64,
    pub currency: String,
    pub status: String,
}

impl From<&SingleUseVirtualCard> for SingleUseVirtualCardDto {
    fn from(card: &SingleUseVirtualCard) -> Self {
        let status = match card.status {
            VirtualCardStatus::Active => "active".to_string(),
            VirtualCardStatus::Frozen => "frozen".to_string(),
            VirtualCardStatus::Capped { .. } => "capped".to_string(),
        };
        Self {
            card_id: card.card_id.clone(),
            merchant_name: card.merchant_name.clone(),
            masked_pan: card.masked_number.clone(),
            cvv: card.cvv.clone(),
            expiry: card.expiry.clone(),
            exact_amount_minor: card.exact_amount_minor,
            currency: card.currency.clone(),
            status,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SingleUseCardResponse {
    pub virtual_card: SingleUseVirtualCardDto,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TimelineActionRequest {
    pub event_id: String,
    pub action: String,
    #[serde(default)]
    pub event_payload: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineActionResponse {
    pub living_timeline: LivingTimelineDataDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToggleProjectResponse {
    pub execution_deck: ExecutionDeckDataDto,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ShareCardRequest {
    pub card: CardSchema,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShareResponse {
    pub share_id: String,
    pub share_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SharedCardResponse {
    pub share_id: String,
    pub card: CardSchema,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerJournalResponse {
    pub entries: Vec<JournalEntry>,
    pub trial_balance: TrialBalanceReport,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct UpdatePreferencesRequest {
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub dietary: Option<Vec<String>>,
    #[serde(default)]
    pub lunch_budget_minor: Option<i64>,
    #[serde(default)]
    pub monthly_budget_minor: Option<i64>,
    #[serde(default)]
    pub home_address: Option<String>,
    #[serde(default)]
    pub work_address: Option<String>,
    #[serde(default)]
    pub frequent_contacts: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdatePreferencesResponse {
    pub user_preferences: UserPreferences,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AddProjectRequest {
    pub title: String,
    pub category: String,
    pub next_action: String,
    #[serde(default)]
    pub due_hint: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct P2pChallengeRequest {
    pub recipient_name: String,
    pub amount_minor: i64,
    #[serde(default)]
    pub memo: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct P2pChallengeResponse {
    pub challenge_id: String,
    pub card: CardSchema,
    pub lcbp_frame_hex: String,
    pub lcbp_header: LcbpHeaderDto,
}

// ============================================================================
// Authentication & Multi-Region Identity DTOs (`liquid-auth`)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthStatusResponse {
    pub authenticated: bool,
    pub user: Option<UserProfile>,
    pub sessions: Vec<SessionRecord>,
    pub passkeys: Vec<PasskeyRecord>,
    pub active_session_id: Option<String>,
    pub supported_regions: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuthLoginRequest {
    pub email: String,
    pub password: String,
    #[serde(default)]
    pub device_label: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuthRegisterRequest {
    pub email: String,
    pub password: String,
    pub display_name: String,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct AuthPasskeyLoginRequest {
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub credential_id: Option<String>,
    #[serde(default)]
    pub device_label: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuthRegisterPasskeyRequest {
    pub device_name: String,
    #[serde(default)]
    pub user_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuthRevokeSessionRequest {
    pub session_id: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct AuthLogoutRequest {
    #[serde(default)]
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuthRegionRequest {
    pub region: String,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthSessionResponse {
    pub auth: AuthResult,
    pub status: AuthStatusResponse,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthRegisterPasskeyResponse {
    pub passkey: PasskeyRecord,
    pub status: AuthStatusResponse,
}

// ============================================================================
// Universal MCP Hub DTOs (`liquid-mcp`)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpListResponse {
    pub servers: Vec<McpServerInfo>,
    pub connected_count: usize,
    pub total_tools: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct McpToggleRequest {
    pub server_id: String,
    #[serde(default)]
    pub connected: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToggleResponse {
    pub server: McpServerInfo,
    pub servers: Vec<McpServerInfo>,
    pub proactive_pulses: Vec<ProactivePulse>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct McpRegisterRequest {
    pub name: String,
    pub endpoint_url: String,
    #[serde(default)]
    pub category: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpRegisterResponse {
    pub server: McpServerInfo,
    pub servers: Vec<McpServerInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct McpCallRequest {
    pub server_id: String,
    pub tool_name: String,
    #[serde(default)]
    pub arguments: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpCallResponse {
    pub server_id: String,
    pub tool_name: String,
    pub card: CardSchema,
    pub lcbp_frame_hex: String,
    pub lcbp_header: LcbpHeaderDto,
    pub latency_ms: f64,
    pub servers: Vec<McpServerInfo>,
}

// ============================================================================
// Proactive Sentinel & AI Autonomy DTOs (`liquid-proactive`)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProactiveSnapshotResponse {
    pub proactive_pulses: Vec<ProactivePulse>,
    pub proactive_goals: Vec<ProactiveGoal>,
    pub proactive_routines: Vec<ProactiveRoutine>,
    pub autonomy_policy: AutonomyPolicy,
    pub pending_permissions: Vec<PermissionRequest>,
    pub ai_audit_log: Vec<AuditLogEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProactivePulseIdRequest {
    pub pulse_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProactiveSnoozeRequest {
    pub pulse_id: String,
    #[serde(default)]
    pub minutes: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProactivePulseUpdateResponse {
    pub pulse: ProactivePulse,
    pub snapshot: ProactiveSnapshotResponse,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProactiveActResponse {
    pub pulse: ProactivePulse,
    pub outcome: EvaluationOutcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<CardSchema>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lcbp_frame_hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lcbp_header: Option<LcbpHeaderDto>,
    pub snapshot: ProactiveSnapshotResponse,
    pub master_deck: MasterDeckStateDto,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct AutonomyUpdateRequest {
    #[serde(default)]
    pub global_level: Option<serde_json::Value>,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub level: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutonomyUpdateResponse {
    pub autonomy_policy: AutonomyPolicy,
    pub snapshot: ProactiveSnapshotResponse,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PermissionResolveRequest {
    pub request_id: String,
    pub decision: PermissionDecision,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionResolveResponse {
    pub resolution: PermissionResolution,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executed_side_effect: Option<String>,
    pub card: CardSchema,
    pub lcbp_frame_hex: String,
    pub lcbp_header: LcbpHeaderDto,
    pub snapshot: ProactiveSnapshotResponse,
    pub master_deck: MasterDeckStateDto,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuditUndoRequest {
    pub audit_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditUndoResponse {
    pub audit_entry: AuditLogEntry,
    pub snapshot: ProactiveSnapshotResponse,
    pub master_deck: MasterDeckStateDto,
}

// ============================================================================
// Proactive Routines & Recent Card History DTOs
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutinesListResponse {
    pub routines: Vec<ProactiveRoutine>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoutineToggleRequest {
    pub routine_id: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoutineCreateRequest {
    pub title: String,
    pub trigger_label: String,
    pub action_summary: String,
    #[serde(default)]
    pub domain: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutineMutationResponse {
    pub routine: ProactiveRoutine,
    pub routines: Vec<ProactiveRoutine>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoutineRunRequest {
    pub routine_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutineRunResponse {
    pub routine: ProactiveRoutine,
    pub outcome: EvaluationOutcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<CardSchema>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lcbp_frame_hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lcbp_header: Option<LcbpHeaderDto>,
    pub snapshot: ProactiveSnapshotResponse,
    pub master_deck: MasterDeckStateDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentCardEntry {
    pub card_id: u64,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub source: String,
    pub created_at: String,
    pub card: CardSchema,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryListResponse {
    pub recent_cards: Vec<RecentCardEntry>,
    pub count: usize,
}

// ============================================================================
// Qelya v0.5.0 Production APIs: Ledger Transfer, Persisted Cards, Analytics, FX
// ============================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct LedgerTransferRequest {
    #[serde(alias = "recipient")]
    pub recipient_name: String,
    pub amount_minor: i64,
    #[serde(default = "default_currency")]
    pub currency: String,
    #[serde(default)]
    pub memo: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerBalancesDto {
    pub checking_minor: i64,
    pub vault_reserved_minor: i64,
    pub remaining_to_live_minor: i64,
    pub currency: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerTransferResponse {
    pub transfer_id: String,
    pub recipient_name: String,
    pub amount_minor: i64,
    pub currency: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memo: Option<String>,
    pub receipt_hash: String,
    pub signature_hex: String,
    pub device_pubkey_hex: String,
    pub journal_entry_id: String,
    pub settled_at: String,
    pub ledger_balanced: bool,
    pub balances: LedgerBalancesDto,
    pub master_deck: MasterDeckStateDto,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PersistCardRequest {
    pub card: CardSchema,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedCardResponse {
    pub id: String,
    pub share_url: String,
    pub source: String,
    pub pinned: bool,
    pub created_at: String,
    pub card: CardSchema,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedCardsListResponse {
    pub cards: Vec<PersistedCardResponse>,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailySpendingPointDto {
    pub day_label: String,
    pub date: String,
    pub amount_minor: i64,
    pub tx_count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpendingCategoryDto {
    pub category: String,
    pub amount_minor: i64,
    pub percentage: f64,
    pub color_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpendingAnalyticsResponse {
    pub currency: String,
    pub total_7d_minor: i64,
    pub daily_average_minor: i64,
    pub active_subscriptions_monthly_minor: i64,
    pub frozen_subscriptions_monthly_minor: i64,
    pub remaining_to_live_minor: i64,
    pub daily_series: Vec<DailySpendingPointDto>,
    pub categories: Vec<SpendingCategoryDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FxRatesResponse {
    pub base: String,
    pub source: String,
    pub live: bool,
    pub updated_at: String,
    pub rates: std::collections::BTreeMap<String, f64>,
}

// ============================================================================
// Qelya v0.7.0 Living Intelligence APIs: Markets, News, Notes CRUD & SSE Stream
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketsResponse {
    pub source: String,
    pub live: bool,
    pub updated_at: String,
    pub assets: Vec<MarketAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsResponse {
    pub source: String,
    pub live: bool,
    pub updated_at: String,
    pub items: Vec<NewsItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteDto {
    pub id: String,
    pub text: String,
    pub done: bool,
    pub pinned: bool,
    pub created_at: String,
    pub updated_at: String,
}

impl From<NoteRecord> for NoteDto {
    fn from(rec: NoteRecord) -> Self {
        Self {
            id: rec.id,
            text: rec.text,
            done: rec.done,
            pinned: rec.pinned,
            created_at: rec.created_at.to_rfc3339(),
            updated_at: rec.updated_at.to_rfc3339(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotesListResponse {
    pub notes: Vec<NoteDto>,
    pub count: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateNoteRequest {
    pub text: String,
    #[serde(default)]
    pub pinned: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct UpdateNoteRequest {
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub done: Option<bool>,
    #[serde(default)]
    pub pinned: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteMutationResponse {
    pub note: NoteDto,
    pub notes: Vec<NoteDto>,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteNoteResponse {
    pub deleted_id: String,
    pub notes: Vec<NoteDto>,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamIntentStageEvent {
    pub stage: String,
    pub label: String,
    pub progress_pct: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response: Option<IntentResponse>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

// ============================================================================
// WebSocket & QUIC Command Contracts
// ============================================================================

/// Envelope for multiplexed WebSocket RPC requests carrying an optional client `req_id`.
#[derive(Debug, Clone, Deserialize)]
pub struct WsClientEnvelope {
    #[serde(default)]
    pub req_id: Option<String>,
    #[serde(flatten)]
    pub command: WsClientCommand,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WsClientCommand {
    Bootstrap,
    Intent {
        input: String,
        #[serde(default)]
        active_card_id: Option<u64>,
    },
    Vision {
        scene: String,
        #[serde(default, alias = "note")]
        image_note: Option<String>,
    },
    Mutate {
        card_id: u64,
        voice_command: String,
        #[serde(default)]
        current_card: Option<CardSchema>,
    },
    PayExecute {
        challenge_id: String,
        idempotency_key: String,
        #[serde(default)]
        hold_duration_ms: Option<u64>,
        #[serde(default)]
        signature_hex: Option<String>,
        #[serde(default)]
        device_pubkey_hex: Option<String>,
        #[serde(default)]
        user_id: Option<String>,
    },
    P2pChallenge {
        recipient_name: String,
        amount_minor: i64,
        #[serde(default)]
        memo: Option<String>,
    },
    SubscriptionControl {
        subscription_id: String,
        status: String,
        #[serde(default)]
        limit_minor: Option<i64>,
    },
    SingleUseCard {
        merchant_name: String,
        exact_amount_minor: i64,
        #[serde(default = "default_currency")]
        currency: String,
    },
    TimelineAction {
        event_id: String,
        action: String,
        #[serde(default)]
        event_payload: Option<serde_json::Value>,
    },
    ProjectToggle {
        project_id: String,
    },
    ProjectAdd {
        title: String,
        category: String,
        next_action: String,
        #[serde(default)]
        due_hint: Option<String>,
    },
    UpdatePreferences {
        #[serde(default)]
        display_name: Option<String>,
        #[serde(default)]
        dietary: Option<Vec<String>>,
        #[serde(default)]
        lunch_budget_minor: Option<i64>,
        #[serde(default)]
        monthly_budget_minor: Option<i64>,
        #[serde(default)]
        home_address: Option<String>,
        #[serde(default)]
        work_address: Option<String>,
        #[serde(default)]
        frequent_contacts: Option<Vec<String>>,
    },
    Share {
        card: CardSchema,
    },
    GetShare {
        share_id: String,
    },
    LedgerJournal,
    // Auth RPC actions
    AuthStatus,
    AuthLogin {
        email: String,
        password: String,
        #[serde(default)]
        device_label: Option<String>,
    },
    AuthRegister {
        email: String,
        password: String,
        display_name: String,
        #[serde(default)]
        region: Option<String>,
        #[serde(default)]
        locale: Option<String>,
        #[serde(default)]
        currency: Option<String>,
    },
    AuthPasskeyLogin {
        #[serde(default)]
        email: Option<String>,
        #[serde(default)]
        credential_id: Option<String>,
        #[serde(default)]
        device_label: Option<String>,
    },
    AuthRegisterPasskey {
        device_name: String,
        #[serde(default)]
        user_id: Option<String>,
    },
    AuthRevokeSession {
        session_id: String,
    },
    AuthLogout {
        #[serde(default)]
        session_id: Option<String>,
    },
    AuthRegion {
        region: String,
        #[serde(default)]
        locale: Option<String>,
        #[serde(default)]
        currency: Option<String>,
    },
    // MCP Hub RPC actions
    McpList,
    McpToggle {
        server_id: String,
        #[serde(default)]
        connected: Option<bool>,
    },
    McpRegister {
        name: String,
        endpoint_url: String,
        #[serde(default)]
        category: Option<String>,
    },
    McpCall {
        server_id: String,
        tool_name: String,
        #[serde(default)]
        arguments: Option<serde_json::Value>,
    },
    // Proactive & AI Autonomy RPC actions
    ProactiveSnapshot,
    ProactiveDismiss {
        pulse_id: String,
    },
    ProactiveSnooze {
        pulse_id: String,
        #[serde(default)]
        minutes: Option<u32>,
    },
    ProactiveAct {
        pulse_id: String,
    },
    AutonomyUpdate {
        #[serde(default)]
        global_level: Option<serde_json::Value>,
        #[serde(default)]
        domain: Option<String>,
        #[serde(default)]
        level: Option<serde_json::Value>,
    },
    PermissionResolve {
        request_id: String,
        decision: PermissionDecision,
    },
    AuditUndo {
        audit_id: String,
    },
    // Proactive Routines & Recent Card History RPC actions
    RoutinesList,
    RoutineToggle {
        routine_id: String,
        enabled: bool,
    },
    RoutineCreate {
        title: String,
        trigger_label: String,
        action_summary: String,
        #[serde(default)]
        domain: Option<String>,
    },
    RoutineRun {
        routine_id: String,
    },
    HistoryList,
    Ping,
}

impl WsClientCommand {
    /// Returns the canonical RPC `kind` name matching the incoming `type` tag.
    #[must_use]
    pub const fn kind_name(&self) -> &'static str {
        match self {
            Self::Bootstrap => "bootstrap",
            Self::Intent { .. } => "intent",
            Self::Vision { .. } => "vision",
            Self::Mutate { .. } => "mutate",
            Self::PayExecute { .. } => "pay_execute",
            Self::P2pChallenge { .. } => "p2p_challenge",
            Self::SubscriptionControl { .. } => "subscription_control",
            Self::SingleUseCard { .. } => "single_use_card",
            Self::TimelineAction { .. } => "timeline_action",
            Self::ProjectToggle { .. } => "project_toggle",
            Self::ProjectAdd { .. } => "project_add",
            Self::UpdatePreferences { .. } => "update_preferences",
            Self::Share { .. } => "share",
            Self::GetShare { .. } => "get_share",
            Self::LedgerJournal => "ledger_journal",
            Self::AuthStatus => "auth_status",
            Self::AuthLogin { .. } => "auth_login",
            Self::AuthRegister { .. } => "auth_register",
            Self::AuthPasskeyLogin { .. } => "auth_passkey_login",
            Self::AuthRegisterPasskey { .. } => "auth_register_passkey",
            Self::AuthRevokeSession { .. } => "auth_revoke_session",
            Self::AuthLogout { .. } => "auth_logout",
            Self::AuthRegion { .. } => "auth_region",
            Self::McpList => "mcp_list",
            Self::McpToggle { .. } => "mcp_toggle",
            Self::McpRegister { .. } => "mcp_register",
            Self::McpCall { .. } => "mcp_call",
            Self::ProactiveSnapshot => "proactive_snapshot",
            Self::ProactiveDismiss { .. } => "proactive_dismiss",
            Self::ProactiveSnooze { .. } => "proactive_snooze",
            Self::ProactiveAct { .. } => "proactive_act",
            Self::AutonomyUpdate { .. } => "autonomy_update",
            Self::PermissionResolve { .. } => "permission_resolve",
            Self::AuditUndo { .. } => "audit_undo",
            Self::RoutinesList => "routines_list",
            Self::RoutineToggle { .. } => "routine_toggle",
            Self::RoutineCreate { .. } => "routine_create",
            Self::RoutineRun { .. } => "routine_run",
            Self::HistoryList => "history_list",
            Self::Ping => "ping",
        }
    }
}

/// Multiplexed WebSocket RPC reply envelope (`{ req_id?, kind, ok, data?, error? }`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WsRpcResponse<T = serde_json::Value> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub req_id: Option<String>,
    pub kind: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl<T> WsRpcResponse<T> {
    #[must_use]
    pub fn ok(req_id: Option<String>, kind: impl Into<String>, data: T) -> Self {
        Self {
            req_id,
            kind: kind.into(),
            ok: true,
            data: Some(data),
            error: None,
        }
    }
}

impl WsRpcResponse<serde_json::Value> {
    #[must_use]
    pub fn err(
        req_id: Option<String>,
        kind: impl Into<String>,
        error: impl Into<String>,
    ) -> Self {
        Self {
            req_id,
            kind: kind.into(),
            ok: false,
            data: None,
            error: Some(error.into()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WsTelemetryEnvelope {
    #[serde(rename = "type")]
    pub kind: String,
    pub frame_seq: u32,
    pub lcbp_frame_hex: String,
    pub lcbp_header: LcbpHeaderDto,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<CardSchema>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub patch: Option<CardPatch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub json_size_bytes: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wasm_telemetry: Option<WasmTelemetryDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_directive: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_meta: Option<serde_json::Value>,
}
