// ============================================================================
// Liquid Cards OS — Strict TypeScript Wire & Schema Types
// Matches Rust crates/liquid-primitives, crates/lcbp-protocol, crates/liquid-ledger,
// crates/liquid-auth, crates/liquid-mcp, crates/liquid-proactive,
// and crates/liquid-gateway exact JSON contracts.
// ============================================================================

import type {
  WeatherWidget,
  HourlyWeather,
  DailyWeather,
} from '../components/primitives/WeatherWidgetView';
import type {
  CalculatorCard,
  CalcSlider,
} from '../components/primitives/CalculatorCardView';
import type {
  QuizCard,
  QuizQuestion,
  QuizOption,
} from '../components/primitives/QuizCardView';
import type {
  KnowledgeCard,
  KeyFact,
  KnowledgeSection,
  KnowledgeSource,
} from '../components/primitives/KnowledgeCardView';
import type { DataTable } from '../components/primitives/DataTableView';
import type {
  PermissionGateCard,
  PermissionDecision,
} from '../components/primitives/PermissionGateView';
import type {
  ProactivePulseDto,
  PulseDomainKey,
  PulseRiskLevel,
  PulseStatusValue,
} from '../components/proactive/ProactivePulseStrip';
import type {
  McpServerDto,
  McpToolSpecDto,
  McpResourceSpecDto,
  RegisterMcpServerPayload,
} from '../components/overlays/ConnectedAppsSheet';
import type {
  AutonomyLevelNum,
  AutonomyLevelWire,
  AutonomyDomainKey,
  AutonomyPolicyDto,
  PermissionRequestDto,
  PermissionDecisionValue,
  AuditLogEntryDto,
  UpdateAutonomyPayload,
} from '../components/overlays/AutonomyCenterSheet';
import type {
  AuthUserProfileDto,
  PasskeyRecordDto,
  SessionRecordDto,
  AuthLoginPayload,
  AuthRegisterPayload,
  AuthUpdateRegionPayload,
} from '../components/overlays/AuthAccountSheet';

export type {
  WeatherWidget,
  HourlyWeather,
  DailyWeather,
  CalculatorCard,
  CalcSlider,
  QuizCard,
  QuizQuestion,
  QuizOption,
  KnowledgeCard,
  KeyFact,
  KnowledgeSection,
  KnowledgeSource,
  DataTable,
  PermissionGateCard,
  PermissionDecision,
  ProactivePulseDto,
  PulseDomainKey,
  PulseRiskLevel,
  PulseStatusValue,
  McpServerDto,
  McpToolSpecDto,
  McpResourceSpecDto,
  RegisterMcpServerPayload,
  AutonomyLevelNum,
  AutonomyLevelWire,
  AutonomyDomainKey,
  AutonomyPolicyDto,
  PermissionRequestDto,
  PermissionDecisionValue,
  AuditLogEntryDto,
  UpdateAutonomyPayload,
  AuthUserProfileDto,
  PasskeyRecordDto,
  SessionRecordDto,
  AuthLoginPayload,
  AuthRegisterPayload,
  AuthUpdateRegionPayload,
};

export type SemanticTone = 'Neutral' | 'Action' | 'Finance' | 'Alert' | 'neutral' | 'action' | 'finance' | 'alert';

export type CardLayer = 'MasterDeck' | 'EphemeralStack';

export type MasterCardKind = 'VaultPay' | 'LivingTimeline' | 'ExecutionDeck' | 'SpatialRadar';

export type TimelineEventStatus =
  | 'Upcoming'
  | 'InProgress'
  | 'Delayed'
  | 'Completed'
  | 'Cancelled'
  | 'upcoming'
  | 'in_progress'
  | 'delayed'
  | 'completed'
  | 'cancelled';

export interface NormalizedSubscriptionStatus {
  type: 'active' | 'frozen' | 'capped';
  limit_minor?: number;
}

// Accepts both API { type: "capped", limit_minor } and Rust enum "Active" | "Frozen" | { Capped: { limit_minor } }
export type RawSubscriptionStatus =
  | NormalizedSubscriptionStatus
  | 'Active'
  | 'Frozen'
  | { Capped: { limit_minor: number } }
  | { type: 'active' | 'frozen' | 'capped'; limit_minor?: number };

export function normalizeSubscriptionStatus(raw: RawSubscriptionStatus): NormalizedSubscriptionStatus {
  if (typeof raw === 'string') {
    const lower = raw.toLowerCase();
    if (lower === 'frozen') return { type: 'frozen' };
    return { type: 'active' };
  }
  if ('Capped' in raw && raw.Capped) {
    return { type: 'capped', limit_minor: raw.Capped.limit_minor };
  }
  if ('type' in raw) {
    const t = raw.type.toLowerCase();
    if (t === 'frozen') return { type: 'frozen' };
    if (t === 'capped') return { type: 'capped', limit_minor: raw.limit_minor };
    return { type: 'active' };
  }
  return { type: 'active' };
}

export function normalizeTone(tone?: SemanticTone): 'neutral' | 'action' | 'finance' | 'alert' {
  if (!tone) return 'neutral';
  const t = tone.toLowerCase();
  if (t === 'action') return 'action';
  if (t === 'finance') return 'finance';
  if (t === 'alert') return 'alert';
  return 'neutral';
}

export function normalizeEventStatus(status: TimelineEventStatus): 'upcoming' | 'in_progress' | 'delayed' | 'completed' | 'cancelled' {
  const s = status.toLowerCase();
  if (s === 'inprogress' || s === 'in_progress') return 'in_progress';
  if (s === 'delayed') return 'delayed';
  if (s === 'completed') return 'completed';
  if (s === 'cancelled') return 'cancelled';
  return 'upcoming';
}

// ============================================================================
// 15 Atomic Pre-Verified Primitives (0x01 .. 0x0F)
// ============================================================================

export interface HeaderStat {
  title: string;
  value: string;
  unit?: string | null;
  delta_badge?: string | null;
  tone: SemanticTone;
}

export interface GeoPoint {
  lat: number;
  lng: number;
}

export interface MapMarker {
  id: string;
  label: string;
  lat: number;
  lng: number;
  eta_min?: number | null;
  price_label?: string | null;
  highlight: boolean;
}

export interface SpatialMiniMap {
  center_lat: number;
  center_lng: number;
  zoom: number;
  route_polyline: GeoPoint[];
  markers: MapMarker[];
}

export interface SelectableOption {
  id: string;
  title: string;
  subtitle?: string | null;
  badge?: string | null;
  metric?: string | null;
  price_minor?: number | null;
  currency?: string | null;
}

export interface OptionSelector {
  prompt: string;
  selected_id?: string | null;
  options: SelectableOption[];
}

export interface SplitParticipant {
  id: string;
  name: string;
  share_minor: number;
  locked: boolean;
  paid: boolean;
}

export interface SplitAllocator {
  total_minor: number;
  currency: string;
  participants: SplitParticipant[];
}

export interface TimeSlot {
  id: string;
  time_label: string;
  margin_label?: string | null;
  conflict: boolean;
  recommended: boolean;
}

export interface TimeSlotPicker {
  date_label: string;
  selected_slot_id?: string | null;
  slots: TimeSlot[];
}

export interface VerifiedPayTrigger {
  challenge_id: string;
  merchant_id: string;
  merchant_name: string;
  amount_minor: number;
  currency: string;
  nonce_hex: string;
  expires_at_epoch: number;
  server_attestation_hex: string;
  hold_duration_ms: number;
  rail: string;
}

export interface SubscriptionGuard {
  subscription_id: string;
  merchant_name: string;
  category: string;
  amount_minor: number;
  currency: string;
  renewal_date: string;
  virtual_card_last4: string;
  status: RawSubscriptionStatus;
}

export interface TimelineEvent {
  id: string;
  time_label: string;
  title: string;
  location?: string | null;
  transit_margin_min?: number | null;
  status: TimelineEventStatus;
  corrective_action?: string | null;
}

export interface TimelineStream {
  current_time_label: string;
  delay_alert?: string | null;
  events: TimelineEvent[];
}

export interface ProjectMicroAction {
  project_id: string;
  title: string;
  category: string;
  progress_pct: number;
  next_action: string;
  due_hint?: string | null;
  completed: boolean;
}

export interface PriceHistoryPoint {
  date_label: string;
  price_minor: number;
}

export interface PriceComparator {
  product_name: string;
  store_price_minor: number;
  best_online_minor: number;
  currency: string;
  merchant_online: string;
  price_history: PriceHistoryPoint[];
  single_use_card_ready: boolean;
}

export interface FilteredListItem {
  id: string;
  title: string;
  subtitle?: string | null;
  price_label?: string | null;
  tags: string[];
  compatible: boolean;
}

export interface FilteredList {
  heading: string;
  filter_tags: string[];
  items: FilteredListItem[];
}

export interface QrPayBadge {
  label: string;
  payload: string;
  share_url?: string | null;
  nfc_ready: boolean;
  amount_minor?: number | null;
  currency?: string | null;
}

export interface AlertBanner {
  tone: SemanticTone;
  title: string;
  message: string;
  action_label?: string | null;
  action_intent?: string | null;
}

export interface ProgressSkeleton {
  stage_label: string;
  progress_pct: number;
  estimated_ms?: number | null;
}

export interface ActionChip {
  id: string;
  label: string;
  intent_command: string;
  tone: SemanticTone;
}

export interface ActionChipRow {
  chips: ActionChip[];
}

export type PrimitiveNode =
  | { HeaderStat: HeaderStat }
  | { SpatialMiniMap: SpatialMiniMap }
  | { OptionSelector: OptionSelector }
  | { SplitAllocator: SplitAllocator }
  | { TimeSlotPicker: TimeSlotPicker }
  | { VerifiedPayTrigger: VerifiedPayTrigger }
  | { SubscriptionGuard: SubscriptionGuard }
  | { TimelineStream: TimelineStream }
  | { ProjectMicroAction: ProjectMicroAction }
  | { PriceComparator: PriceComparator }
  | { FilteredList: FilteredList }
  | { QrPayBadge: QrPayBadge }
  | { AlertBanner: AlertBanner }
  | { ProgressSkeleton: ProgressSkeleton }
  | { ActionChipRow: ActionChipRow }
  | { WeatherWidget: WeatherWidget }
  | { CalculatorCard: CalculatorCard }
  | { QuizCard: QuizCard }
  | { KnowledgeCard: KnowledgeCard }
  | { DataTable: DataTable }
  | { PermissionGateCard: PermissionGateCard };

export interface CardSchema {
  card_id: number;
  title: string;
  subtitle?: string | null;
  layer: CardLayer;
  master_kind?: MasterCardKind | null;
  tone: SemanticTone;
  ttl_seconds?: number | null;
  revision: number;
  nodes: PrimitiveNode[];
}

// ============================================================================
// Master Deck & Gateway REST / WS Contracts
// ============================================================================

export interface SubscriptionItem {
  id: string;
  merchant_id: string;
  merchant_name: string;
  category: string;
  amount_minor: number;
  currency: string;
  renewal_date: string;
  virtual_card_last4: string;
  status: RawSubscriptionStatus;
}

export interface RecentTransaction {
  id: string;
  merchant_name: string;
  amount_minor: number;
  currency: string;
  timestamp: string;
  category: string;
}

export interface VaultPayData {
  checking_minor: number;
  vault_reserved_minor: number;
  remaining_to_live_minor: number;
  currency: string;
  subscriptions: SubscriptionItem[];
  recent_transactions: RecentTransaction[];
}

export interface LivingTimelineData {
  current_time_label: string;
  delay_alert?: string | null;
  events: TimelineEvent[];
}

export interface ExecutionDeckData {
  projects: ProjectMicroAction[];
}

export interface TransitNearby {
  line: string;
  station: string;
  eta_min: number;
  status: string;
}

export interface ReturnRoute {
  destination: string;
  eta_min: number;
  mode: string;
  points: [number, number][];
}

export interface RadarMerchant {
  service_id: string;
  name: string;
  category: string;
  walk_min: number;
  lat: number;
  lng: number;
  price_hint: string;
}

export interface SpatialRadarData {
  center_lat: number;
  center_lng: number;
  transit_nearby: TransitNearby[];
  return_route: ReturnRoute;
  merchants: RadarMerchant[];
}

export interface MasterDeckState {
  vault_pay: VaultPayData;
  living_timeline: LivingTimelineData;
  execution_deck: ExecutionDeckData;
  spatial_radar: SpatialRadarData;
}

export interface LcbpHeaderDto {
  magic: number | string;
  version: number | string;
  frame_type: string;
  card_id: number | string;
  payload_len: number;
  auth_tag_hex: string;
}

export interface WasmTelemetry {
  service_id: string;
  fuel_consumed: number;
  fuel_budget: number;
  duration_us: number;
  egress_checks: string[];
}

export interface UserPreferences {
  user_id?: string;
  display_name?: string;
  dietary?: string[];
  lunch_budget_minor?: number;
  monthly_budget_minor?: number;
  currency?: string;
  home_address?: string;
  work_address?: string;
  frequent_contacts?: string[];
  [key: string]: unknown;
}

export interface UpdatePreferencesPayload {
  display_name?: string;
  dietary?: string[];
  lunch_budget_minor?: number;
  monthly_budget_minor?: number;
  home_address?: string;
  work_address?: string;
  frequent_contacts?: string[];
}

export interface UpdatePreferencesResponse {
  user_preferences: UserPreferences;
}

export interface NewProjectPayload {
  title: string;
  category: string;
  next_action: string;
  due_hint?: string;
}

export interface P2pChallengeResponse {
  challenge_id: string;
  card: CardSchema;
  lcbp_frame_hex: string;
  lcbp_header: LcbpHeaderDto;
}

export interface SubscriptionControlResponse {
  subscription: SubscriptionItem;
  master_deck: MasterDeckState;
}

export interface SingleUseCardResponse {
  virtual_card: SingleUseVirtualCard;
}

export interface TimelineAddEventPayload {
  title: string;
  time_label: string;
  location?: string;
}

export interface TimelineActionResponse {
  living_timeline: LivingTimelineData;
}

export interface ToggleProjectResponse {
  execution_deck: ExecutionDeckData;
}

export interface BootstrapResponse {
  session_key_hex: string;
  device_pubkey_hex: string;
  user_preferences: UserPreferences;
  master_deck: MasterDeckState;
  lsm_services: Array<Record<string, unknown>>;
  metrics: Record<string, unknown>;
  auth_profile?: AuthStatusResponse;
  mcp_servers?: McpServerDto[];
  proactive_pulses?: ProactivePulseDto[];
  proactive_goals?: ProactiveGoalDto[];
  proactive_routines?: ProactiveRoutineDto[];
  recent_cards?: CardSchema[];
  autonomy_policy?: AutonomyPolicyDto;
  pending_permissions?: PermissionRequestDto[];
  ai_audit_log?: AuditLogEntryDto[];
}

export type SurfaceDirective =
  | 'bank'
  | 'timeline'
  | 'projects'
  | 'nearby'
  | 'timer'
  | 'markets'
  | 'notes'
  | 'clear';

export interface SurfaceMeta {
  duration_seconds?: number;
  label?: string;
  is_stopwatch?: boolean;
  created_note_id?: string;
  created_note_text?: string;
}

export interface IntentResponse {
  card: CardSchema;
  tier: string;
  latency_ms: number;
  lcbp_frame_hex: string;
  lcbp_header: LcbpHeaderDto;
  lcbp_size_bytes: number;
  json_size_bytes: number;
  wasm_telemetry?: WasmTelemetry | null;
  surface_directive?: SurfaceDirective | null;
  surface_meta?: SurfaceMeta | null;
}

export interface MutateResponse {
  card: CardSchema;
  patch: unknown;
  latency_ms: number;
  lcbp_frame_hex: string;
  lcbp_header: LcbpHeaderDto;
}

export type VisionSceneId = 'invoice' | 'foreign_menu' | 'event_poster' | 'retail_product';

export interface VisionStageFrame {
  stage_ms: number;
  frame_type: string;
  lcbp_frame_hex: string;
  lcbp_header: LcbpHeaderDto;
}

export interface VisionResponse {
  frames: VisionStageFrame[];
  card: CardSchema;
  latency_ms: number;
  wasm_telemetry?: WasmTelemetry | null;
}

export interface PaymentReceipt {
  receipt_id: string;
  challenge_id: string;
  merchant_name: string;
  amount_minor: number;
  currency: string;
  signature_hex: string;
  device_pubkey_hex: string;
  settled_at: string;
  journal_entry_id: string;
}

export interface PayExecuteResponse {
  receipt: PaymentReceipt;
  master_deck: MasterDeckState;
  journal_entry: JournalEntry;
  lcbp_close_frame_hex: string;
}

export interface SingleUseVirtualCard {
  card_id: string;
  merchant_name: string;
  masked_pan: string;
  cvv: string;
  expiry: string;
  exact_amount_minor: number;
  currency: string;
  status: string;
}

export interface JournalLine {
  id: string;
  entry_id: string;
  account: string;
  owner_id: string;
  direction: 'DEBIT' | 'CREDIT';
  amount_minor: number;
  currency: string;
}

export interface JournalEntry {
  id: string;
  entry_type: string;
  reference_id?: string | null;
  description: string;
  created_at_epoch: number;
  lines: JournalLine[];
}

export interface TrialBalanceReport {
  total_entries: number;
  total_lines: number;
  global_debits_minor: number;
  global_credits_minor: number;
  global_drift_minor: number;
  is_balanced: boolean;
}

export interface LedgerJournalResponse {
  entries: JournalEntry[];
  trial_balance: TrialBalanceReport;
}

export interface ShareResponse {
  share_id: string;
  share_url: string;
}

export interface SharedCardResponse {
  share_id: string;
  card: CardSchema;
  created_at: string;
}

export interface TelemetryFrameLog {
  id: string;
  timestamp: string;
  source: 'ws-binary' | 'rest' | 'local-tier0';
  opCode: string;
  magicHex: string;
  versionHex: string;
  cardId: string;
  payloadLen: number;
  totalBytes: number;
  jsonBytes?: number;
  authTagHex: string;
  rawHex: string;
  tier?: string;
  latencyMs?: number;
  verifiedWire: boolean;
  wasmTelemetry?: WasmTelemetry | null;
  signatureHex?: string;
}

// ============================================================================
// Wave 2: Auth, Universal MCP Hub, Proactive Sentinel & AI Autonomy DTOs
// ============================================================================

export interface AuthStatusResponse {
  authenticated: boolean;
  user: AuthUserProfileDto | null;
  sessions: SessionRecordDto[];
  passkeys: PasskeyRecordDto[];
  active_session_id: string | null;
  supported_regions: string[];
}

export interface AuthSessionResponse {
  auth: Record<string, unknown>;
  status: AuthStatusResponse;
}

export interface AuthRegisterPasskeyResponse {
  passkey: PasskeyRecordDto;
  status: AuthStatusResponse;
}

export interface AuthPasskeyLoginRequestPayload {
  email?: string;
  credential_id?: string;
  device_label?: string;
}

export interface AuthRegisterRequestPayload {
  email: string;
  password: string;
  display_name: string;
  region?: string;
  data_region?: string;
  locale?: string;
  currency?: string;
}

export interface AuthUpdateRegionRequestPayload {
  region?: string;
  data_region?: string;
  locale?: string;
  currency?: string;
}

export interface McpListResponse {
  servers: McpServerDto[];
  connected_count: number;
  total_tools: number;
}

export interface McpToggleResponse {
  server: McpServerDto;
  servers: McpServerDto[];
  proactive_pulses: ProactivePulseDto[];
}

export interface McpRegisterResponse {
  server: McpServerDto;
  servers: McpServerDto[];
}

export interface McpCallResponse {
  server_id: string;
  tool_name: string;
  card: CardSchema;
  lcbp_frame_hex: string;
  lcbp_header: LcbpHeaderDto;
  latency_ms: number;
  servers: McpServerDto[];
}

export interface ProactiveGoalDto {
  goal_id: string;
  title: string;
  description: string;
  domain: AutonomyDomainKey;
  active: boolean;
}

export interface ProactiveRoutineDto {
  routine_id: string;
  title: string;
  trigger_label: string;
  schedule_hint?: string;
  action_summary: string;
  domain: AutonomyDomainKey;
  risk_level?: 'low' | 'moderate' | 'high';
  enabled: boolean;
  last_run_label?: string | null;
  runs_count: number;
  action_command?: string;
}

export interface CreateRoutinePayload {
  title: string;
  trigger_label: string;
  action_summary: string;
  domain?: AutonomyDomainKey;
}

export interface RoutinesListResponse {
  routines: ProactiveRoutineDto[];
}

export interface RoutineMutationResponse {
  routine: ProactiveRoutineDto;
  routines: ProactiveRoutineDto[];
}

export interface RoutineRunResponse {
  routine: ProactiveRoutineDto;
  routines?: ProactiveRoutineDto[];
  outcome: ProactiveEvaluationOutcome;
  card?: CardSchema | null;
  lcbp_frame_hex?: string | null;
  lcbp_header?: LcbpHeaderDto | null;
  snapshot?: ProactiveSnapshotResponse;
  master_deck?: MasterDeckState;
}

export interface HistoryListResponse {
  recent_cards: CardSchema[];
}

export interface ProactiveSnapshotResponse {
  proactive_pulses: ProactivePulseDto[];
  proactive_goals: ProactiveGoalDto[];
  proactive_routines?: ProactiveRoutineDto[];
  autonomy_policy: AutonomyPolicyDto;
  pending_permissions: PermissionRequestDto[];
  ai_audit_log: AuditLogEntryDto[];
}

export interface ProactivePulseUpdateResponse {
  pulse: ProactivePulseDto;
  snapshot: ProactiveSnapshotResponse;
}

export type ProactiveEvaluationOutcome =
  | {
      kind: 'requires_biometric_pay';
      reason: string;
      min_hold_ms: number;
      required_primitive: string;
      audit_entry: AuditLogEntryDto;
    }
  | {
      kind: 'auto_executed';
      message: string;
      audit_entry: AuditLogEntryDto;
    }
  | {
      kind: 'permission_required';
      request: PermissionRequestDto;
      permission_card: CardSchema;
    };

export interface ProactiveActResponse {
  pulse: ProactivePulseDto;
  outcome: ProactiveEvaluationOutcome;
  card?: CardSchema | null;
  lcbp_frame_hex?: string | null;
  lcbp_header?: LcbpHeaderDto | null;
  snapshot: ProactiveSnapshotResponse;
  master_deck: MasterDeckState;
}

export interface AutonomyUpdateResponse {
  autonomy_policy: AutonomyPolicyDto;
  snapshot: ProactiveSnapshotResponse;
}

export interface PermissionResolutionDto {
  request: PermissionRequestDto;
  executed: boolean;
  new_domain_level: AutonomyLevelWire;
  audit_entry: AuditLogEntryDto;
  updated_card: CardSchema;
}

export interface PermissionResolveResponse {
  resolution: PermissionResolutionDto;
  executed_side_effect?: string | null;
  card: CardSchema;
  lcbp_frame_hex: string;
  lcbp_header: LcbpHeaderDto;
  snapshot: ProactiveSnapshotResponse;
  master_deck: MasterDeckState;
}

export interface AuditUndoResponse {
  audit_entry: AuditLogEntryDto;
  snapshot: ProactiveSnapshotResponse;
  master_deck: MasterDeckState;
}

// ============================================================================
// v0.5.0 Production Gateway DTOs (exact contracts with liquid-gateway #85)
// ============================================================================

export interface HealthStatusResponse {
  status: string;
  service?: string;
  protocol?: string;
  version: string;
  llm_provider?: 'gemini' | 'openai' | 'local_engine' | string;
  http_port?: number;
  quic_port?: number;
  ledger_balanced?: boolean;
  uptime_seconds?: number;
  active_sessions?: number;
  active_ws_connections?: number;
  storage_backend?: string;
  subsystems?: Record<string, string>;
  metrics?: Record<string, number>;
}

export interface SpendingDayPoint {
  day_label: string;
  date: string;
  amount_minor: number;
  tx_count: number;
}

export interface SpendingCategoryBreakdown {
  category: string;
  amount_minor: number;
  percentage: number;
  color_token: string;
}

export interface SpendingAnalyticsResponse {
  currency: string;
  total_7d_minor: number;
  daily_average_minor: number;
  active_subscriptions_monthly_minor: number;
  frozen_subscriptions_monthly_minor: number;
  remaining_to_live_minor: number;
  daily_series: SpendingDayPoint[];
  categories: SpendingCategoryBreakdown[];
}

export interface LedgerTransferPayload {
  recipient_name: string;
  amount_minor: number;
  currency?: string;
  memo?: string;
  category?: string;
  idempotency_key?: string;
}

export interface LedgerBalancesDto {
  checking_minor: number;
  vault_reserved_minor: number;
  remaining_to_live_minor: number;
  currency: string;
}

export interface LedgerTransferResponse {
  transfer_id: string;
  recipient_name: string;
  amount_minor: number;
  currency: string;
  memo?: string | null;
  receipt_hash: string;
  signature_hex: string;
  device_pubkey_hex: string;
  journal_entry_id: string;
  settled_at: string;
  ledger_balanced: boolean;
  balances: LedgerBalancesDto;
  master_deck: MasterDeckState;
}

export interface CardSnapshotResponse {
  id: string;
  share_url: string;
  source?: string;
  pinned?: boolean;
  created_at: string;
  card: CardSchema;
}

export interface FxRatesResponse {
  base: string;
  source: string;
  live: boolean;
  updated_at: string;
  rates: Record<string, number>;
}

// ============================================================================
// v0.7.0 Living Intelligence DTOs (exact contracts with liquid-gateway #123)
// ============================================================================

export type StreamStageName = 'understanding' | 'live_data' | 'composing' | 'ready';

export interface IntentStreamEvent {
  stage: StreamStageName | string;
  label: string;
  progress_pct: number;
  response?: IntentResponse;
}

export interface MarketAssetDto {
  id: string;
  symbol: string;
  name: string;
  price_eur: number;
  price_usd: number;
  change_24h_pct: number;
  sparkline: number[];
}

export interface MarketsResponse {
  source: string;
  live: boolean;
  updated_at: string;
  assets: MarketAssetDto[];
}

export interface NewsItemDto {
  id: string;
  title: string;
  summary: string;
  category: string;
  source: string;
  url: string;
  published_at: string;
}

export interface NewsResponse {
  source: string;
  live: boolean;
  updated_at: string;
  items: NewsItemDto[];
}

export interface NoteRecord {
  id: string;
  text: string;
  done: boolean;
  pinned: boolean;
  created_at: string;
  updated_at: string;
}

export interface NotesListResponse {
  notes: NoteRecord[];
  count: number;
}

export interface NoteMutationResponse {
  note: NoteRecord;
  notes: NoteRecord[];
  count: number;
}

export interface NoteDeleteResponse {
  deleted_id: string;
  notes: NoteRecord[];
  count: number;
}

export interface TimerUiState {
  label: string;
  totalSeconds: number;
  remainingSeconds: number;
  elapsedSeconds: number;
  isRunning: boolean;
  isStopwatch: boolean;
  completed: boolean;
}




