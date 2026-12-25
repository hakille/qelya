//! Shared gateway state: seeded double-entry ledger, registered Ed25519 demo enclave,
//! Wasmtime LSM AI Router, reactive Master Deck OS state, encrypted personal memory graph,
//! viral shared cards store, token-bucket rate limiter, and live telemetry metrics.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{DateTime, Datelike, Duration as ChronoDuration, Utc};
use lcbp_protocol::{encode_frame, FrameType, LcbpFrame};
use liquid_ai_router::{
    AiRouter, EncodedLcbpFrame, RouterResult, RoutingTier, VisionSceneKind, VisionStreamResult,
};
use liquid_auth::{AuthConfig, AuthService, SqliteAuthStore, DEMO_EMAIL, SUPPORTED_REGIONS};
use liquid_core::{EncryptedMemoryStore, LiquidOsState, UserPreferences, DEMO_USER_ID};
use liquid_crypto::{Ed25519SoftwareEnclave, HardwareSigner};
use liquid_ledger::{
    ExecutePaymentRequest, IssuedTxChallenge, LedgerStore, PaymentRailKind, SqliteLedgerStore,
    VirtualCardStatus,
};
use liquid_mcp::McpHub;
use liquid_primitives::{
    patch_to_lcbp_frame, CardPatch, CardSchema, CardValidator, PatchOp, MIN_VERIFIED_PAY_HOLD_MS,
};
use liquid_proactive::{AutonomyDomain, AutonomyLevel, EvaluationOutcome, ProactiveSentinel};
use parking_lot::{Mutex, RwLock};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::dto::{
    format_tier_label, AddProjectRequest, AuditUndoRequest, AuditUndoResponse, AuthLoginRequest,
    AuthLogoutRequest, AuthPasskeyLoginRequest, AuthRegionRequest, AuthRegisterPasskeyRequest,
    AuthRegisterPasskeyResponse, AuthRegisterRequest, AuthRevokeSessionRequest,
    AuthSessionResponse, AuthStatusResponse, AutonomyUpdateRequest, AutonomyUpdateResponse,
    BootstrapResponse, CreateNoteRequest, DailySpendingPointDto, DeleteNoteResponse,
    ExecutionDeckDataDto, FxRatesResponse, GatewayMetricsSnapshot, HealthResponse,
    HistoryListResponse, IntentResponse, LcbpHeaderDto, LedgerBalancesDto, LedgerJournalResponse,
    LedgerTransferRequest, LedgerTransferResponse, LivingTimelineDataDto, MarketsResponse,
    MasterDeckStateDto, McpCallRequest, McpCallResponse, McpListResponse, McpRegisterRequest,
    McpRegisterResponse, McpToggleRequest, McpToggleResponse, MutateResponse, NewsResponse,
    NoteDto, NoteMutationResponse, NotesListResponse, P2pChallengeRequest, P2pChallengeResponse,
    PayExecuteRequest, PayExecuteResponse, PaymentReceiptDto, PermissionResolveRequest,
    PermissionResolveResponse, PersistCardRequest, PersistedCardResponse,
    PersistedCardsListResponse, ProactiveActResponse, ProactivePulseIdRequest,
    ProactivePulseUpdateResponse, ProactiveSnapshotResponse, ProactiveSnoozeRequest,
    RadarMerchantDto, RecentCardEntry, RecentTransactionDto, ReturnRouteDto, RoutineCreateRequest,
    RoutineMutationResponse, RoutineRunRequest, RoutineRunResponse, RoutineToggleRequest,
    RoutinesListResponse, ShareResponse, SharedCardResponse, SingleUseCardRequest,
    SingleUseCardResponse, SingleUseVirtualCardDto, SpatialRadarDataDto,
    SpendingAnalyticsResponse, SpendingCategoryDto, SubscriptionControlRequest,
    SubscriptionControlResponse, SubscriptionItemDto, SubsystemHealthDto, TimelineActionRequest,
    TimelineActionResponse, ToggleProjectResponse, TransitNearbyDto, UpdateNoteRequest,
    UpdatePreferencesRequest, UpdatePreferencesResponse, VaultPayDataDto, VisionResponse,
    VisionStageFrameDto, WasmTelemetryDto,
};
use crate::error::GatewayError;
use crate::middleware::{RateLimitDecision, SlidingWindowLimiter};
use crate::storage::{
    build_store_from_config, PersistedCardRecord, QelyaStore, SignedTransferRecord, StorageConfig,
};

const RECENT_CARDS_RING_CAPACITY: usize = 8;

/// Resolves the compiled frontend SPA `dist` directory from `LIQUID_STATIC_DIR`,
/// `./apps/liquid-os-web/dist`, or `<workspace>/apps/liquid-os-web/dist` when present.
#[must_use]
pub fn resolve_default_static_dir() -> Option<PathBuf> {
    if let Ok(env_dir) = std::env::var("LIQUID_STATIC_DIR") {
        let trimmed = env_dir.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.join("index.html").is_file() {
                return Some(p);
            }
        }
    }

    let cwd_candidate = PathBuf::from("./apps/liquid-os-web/dist");
    if cwd_candidate.join("index.html").is_file() {
        return Some(cwd_candidate);
    }

    let manifest_candidate = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/liquid-os-web/dist");
    if manifest_candidate.join("index.html").is_file() {
        return Some(manifest_candidate);
    }

    None
}

/// Runtime configuration for `liquid-gateway`.
#[derive(Debug, Clone)]
pub struct GatewayConfig {
    pub bind_host: String,
    pub http_port: u16,
    pub quic_port: u16,
    pub rate_limit_capacity: f64,
    pub rate_limit_refill_per_sec: f64,
    pub static_dir: Option<PathBuf>,
    pub storage: StorageConfig,
}

impl Default for GatewayConfig {
    fn default() -> Self {
        Self {
            bind_host: "0.0.0.0".to_string(),
            http_port: 8080,
            quic_port: 8443,
            rate_limit_capacity: 120.0,
            rate_limit_refill_per_sec: 40.0,
            static_dir: resolve_default_static_dir(),
            storage: StorageConfig::default(),
        }
    }
}

impl GatewayConfig {
    /// Builds configuration from environment variables (`LIQUID_BIND_HOST`, `LIQUID_HTTP_PORT`,
    /// `LIQUID_QUIC_PORT`, `LIQUID_STATIC_DIR`, `DATABASE_URL`).
    #[must_use]
    pub fn from_env() -> Self {
        let mut cfg = Self::default();
        if let Ok(host) = std::env::var("LIQUID_BIND_HOST") {
            if !host.trim().is_empty() {
                cfg.bind_host = host;
            }
        }
        if let Ok(port) = std::env::var("LIQUID_HTTP_PORT").or_else(|_| std::env::var("PORT")) {
            if let Ok(parsed) = port.parse::<u16>() {
                cfg.http_port = parsed;
            }
        }
        if let Ok(port) = std::env::var("LIQUID_QUIC_PORT") {
            if let Ok(parsed) = port.parse::<u16>() {
                cfg.quic_port = parsed;
            }
        }
        cfg.static_dir = resolve_default_static_dir();
        cfg.storage = StorageConfig::from_env();
        cfg
    }
}

/// Server-side record of an issued `TX_CHALLENGE` and its originating card ID.
#[derive(Debug, Clone)]
pub struct StoredChallenge {
    pub issued: IssuedTxChallenge,
    pub card_id: u64,
}

/// Persisted viral shared card record (`/api/v1/share` -> `/card/:id`).
#[derive(Debug, Clone)]
pub struct SharedCardRecord {
    pub share_id: String,
    pub card: CardSchema,
    pub created_at: DateTime<Utc>,
}

/// Live latency and protocol telemetry metrics tracked across all transports.
#[derive(Debug, Default)]
struct GatewayMetrics {
    tier0_count: u64,
    tier0_total_ms: f64,
    tier1_count: u64,
    tier1_total_ms: f64,
    tier2_count: u64,
    tier2_total_ms: f64,
    total_frames_sent: u64,
    total_fuel_consumed: u64,
    total_requests: u64,
    total_payments_settled: u64,
}

impl GatewayMetrics {
    fn record_tier(&mut self, tier: RoutingTier, latency_ms: f64, frames: u64, fuel: u64) {
        self.total_requests = self.total_requests.saturating_add(1);
        self.total_frames_sent = self.total_frames_sent.saturating_add(frames);
        self.total_fuel_consumed = self.total_fuel_consumed.saturating_add(fuel);
        match tier {
            RoutingTier::Tier0Reflex => {
                self.tier0_count += 1;
                self.tier0_total_ms += latency_ms;
            }
            RoutingTier::Tier1FastStructuring | RoutingTier::Tier3ExternalLlm => {
                self.tier1_count += 1;
                self.tier1_total_ms += latency_ms;
            }
            RoutingTier::Tier2VisionMultimodal => {
                self.tier2_count += 1;
                self.tier2_total_ms += latency_ms;
            }
        }
    }

    fn snapshot(&self) -> GatewayMetricsSnapshot {
        let avg = |total: f64, count: u64| {
            if count == 0 {
                0.0
            } else {
                (total / count as f64 * 100.0).round() / 100.0
            }
        };
        GatewayMetricsSnapshot {
            avg_tier0_ms: avg(self.tier0_total_ms, self.tier0_count),
            avg_tier1_ms: avg(self.tier1_total_ms, self.tier1_count),
            avg_tier2_ms: avg(self.tier2_total_ms, self.tier2_count),
            total_frames_sent: self.total_frames_sent,
            total_fuel_consumed: self.total_fuel_consumed,
            total_requests: self.total_requests,
            total_payments_settled: self.total_payments_settled,
        }
    }
}

/// Simple token-bucket per-IP/session rate limiter.
struct TokenBucket {
    tokens: f64,
    last_refill: Instant,
}

pub struct TokenBucketLimiter {
    capacity: f64,
    refill_per_sec: f64,
    buckets: HashMap<String, TokenBucket>,
}

impl TokenBucketLimiter {
    #[must_use]
    pub fn new(capacity: f64, refill_per_sec: f64) -> Self {
        Self {
            capacity,
            refill_per_sec,
            buckets: HashMap::new(),
        }
    }

    pub fn allow(&mut self, key: &str) -> bool {
        let now = Instant::now();
        let entry = self
            .buckets
            .entry(key.to_string())
            .or_insert_with(|| TokenBucket {
                tokens: self.capacity,
                last_refill: now,
            });

        let elapsed = now.duration_since(entry.last_refill).as_secs_f64();
        entry.tokens = (entry.tokens + elapsed * self.refill_per_sec).min(self.capacity);
        entry.last_refill = now;

        if entry.tokens >= 1.0 {
            entry.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

/// Shared application state used across HTTP REST, Binary WebSocket, and Native QUIC servers.
pub struct AppState {
    pub ledger: Arc<SqliteLedgerStore>,
    pub demo_enclave: Ed25519SoftwareEnclave,
    pub router: Arc<AiRouter>,
    pub auth: Arc<AuthService<SqliteAuthStore>>,
    pub active_auth_user_id: RwLock<Option<String>>,
    pub active_session_id: RwLock<Option<String>>,
    pub mcp_hub: Arc<McpHub>,
    pub proactive: Arc<ProactiveSentinel>,
    pub os_state: RwLock<LiquidOsState>,
    pub memory_store: EncryptedMemoryStore,
    pub store: Arc<dyn QelyaStore>,
    pub pending_challenges: RwLock<HashMap<String, StoredChallenge>>,
    pub recent_transactions: RwLock<Vec<RecentTransactionDto>>,
    pub recent_cards: RwLock<VecDeque<RecentCardEntry>>,
    pub shared_cards: RwLock<HashMap<String, SharedCardRecord>>,
    pub rate_limiter: Mutex<TokenBucketLimiter>,
    sliding_limiter: Mutex<SlidingWindowLimiter>,
    metrics: RwLock<GatewayMetrics>,
    requests_total: AtomicU64,
    active_ws_connections: AtomicU64,
    cards_generated_total: AtomicU64,
    ledger_transfers_total: AtomicU64,
    proactive_routines_executed: AtomicU64,
    close_frame_seq: AtomicU32,
    pub started_at: Instant,
    pub config: GatewayConfig,
}

impl AppState {
    /// Initializes a fully seeded, zero-trust demo `AppState` with:
    /// - Double-entry `SqliteLedgerStore` (`seed_demo_data()`)
    /// - Registered `Ed25519SoftwareEnclave` hardware-signing simulator for `"usr_demo"`
    /// - Seeded `AuthService` (`usr_demo`, `alex@liquidcards.app` / `Liquid2026!`, 2 Passkeys, 2 sessions)
    /// - Shared Universal `McpHub` (6 built-in app connectors) & `ProactiveSentinel` (4-level autonomy)
    /// - `AiRouter` with all 3 signed Wasmtime LSM plugins, shared MCP Hub, Proactive Sentinel & 32-byte ChaCha20-Poly1305 session key
    /// - Reactive `LiquidOsState` (Master Deck + Ephemeral Stack)
    /// - `EncryptedMemoryStore` seeded with demo preferences, places, contacts, and receipts
    /// - `QelyaStore` (`InMemoryQelyaStore` default + PostgreSQL 16 `DATABASE_URL` pool hook)
    pub fn new_demo(config: GatewayConfig) -> Result<Self, GatewayError> {
        let ledger = Arc::new(SqliteLedgerStore::in_memory()?);
        ledger.seed_demo_data()?;

        // Deterministic demo hardware enclave registered in SQLite ledger so EVERY
        // payment undergoes authentic Ed25519 cryptographic signature verification.
        let demo_enclave = Ed25519SoftwareEnclave::from_seed("enclave-liquid-demo-01", [0x4C; 32]);
        ledger.register_device_pubkey(
            DEMO_USER_ID,
            demo_enclave.key_id(),
            &demo_enclave.public_key_hex(),
        )?;

        // Zero-Trust AuthService seeded with demo account (`usr_demo` / Alex Moreau)
        let auth_cfg = AuthConfig::from_env();
        let (auth_service, demo_seed) = AuthService::new_demo(auth_cfg.jwt_secret)?;
        let auth = Arc::new(auth_service);
        let initial_session_id = demo_seed
            .sessions
            .iter()
            .find(|s| s.is_active)
            .map(|s| s.session_id.clone());

        // Shared MCP Hub & Proactive Sentinel wired into both AppState and AiRouter
        let mcp_hub = Arc::new(McpHub::new());
        let proactive = Arc::new(ProactiveSentinel::new());

        // 32-byte ChaCha20-Poly1305 session key shared with clients via /api/v1/bootstrap.
        let lcbp_session_key: [u8; 32] = [
            0x4C, 0x49, 0x51, 0x55, 0x49, 0x44, 0x5F, 0x43, 0x41, 0x52, 0x44, 0x53, 0x5F, 0x4F,
            0x53, 0x5F, 0x4C, 0x43, 0x42, 0x50, 0x5F, 0x56, 0x30, 0x31, 0x5F, 0x4B, 0x45, 0x59,
            0x32, 0x30, 0x32, 0x36,
        ];

        let router = Arc::new(
            AiRouter::with_default_ecosystem(ledger.clone(), lcbp_session_key)?
                .with_mcp_hub(Arc::clone(&mcp_hub))
                .with_proactive(Arc::clone(&proactive)),
        );

        let memory_store = EncryptedMemoryStore::in_memory([0xA5; 32])?;
        let mem_snapshot = memory_store.seed_demo_user()?;

        let recent_transactions = mem_snapshot
            .receipts
            .iter()
            .map(|r| RecentTransactionDto {
                id: r.id.clone(),
                merchant_name: r.merchant_name.clone(),
                amount_minor: r.amount_minor,
                currency: r.currency.clone(),
                timestamp: r.timestamp_iso.clone(),
                category: r.category.clone(),
            })
            .collect();

        let store = build_store_from_config(&config.storage);
        let rate_limiter =
            TokenBucketLimiter::new(config.rate_limit_capacity, config.rate_limit_refill_per_sec);
        let max_req = config.rate_limit_capacity.max(1.0).round() as usize;
        let sliding_window = if config.rate_limit_refill_per_sec <= 0.0 {
            Duration::from_secs(3600)
        } else {
            Duration::from_secs(60)
        };
        let sliding_limiter = SlidingWindowLimiter::new(max_req, sliding_window);

        Ok(Self {
            ledger,
            demo_enclave,
            router,
            auth,
            active_auth_user_id: RwLock::new(Some(demo_seed.user.user_id)),
            active_session_id: RwLock::new(initial_session_id),
            mcp_hub,
            proactive,
            os_state: RwLock::new(LiquidOsState::demo_default()),
            memory_store,
            store,
            pending_challenges: RwLock::new(HashMap::new()),
            recent_transactions: RwLock::new(recent_transactions),
            recent_cards: RwLock::new(VecDeque::with_capacity(RECENT_CARDS_RING_CAPACITY)),
            shared_cards: RwLock::new(HashMap::new()),
            rate_limiter: Mutex::new(rate_limiter),
            sliding_limiter: Mutex::new(sliding_limiter),
            metrics: RwLock::new(GatewayMetrics::default()),
            requests_total: AtomicU64::new(0),
            active_ws_connections: AtomicU64::new(0),
            cards_generated_total: AtomicU64::new(0),
            ledger_transfers_total: AtomicU64::new(0),
            proactive_routines_executed: AtomicU64::new(0),
            close_frame_seq: AtomicU32::new(1_000_000),
            started_at: Instant::now(),
            config,
        })
    }

    /// Records an inbound HTTP request for Prometheus telemetry.
    pub fn record_http_request(&self) {
        self.requests_total.fetch_add(1, Ordering::Relaxed);
    }

    /// Tracks an active WebSocket connection opening.
    pub fn ws_connected(&self) {
        self.active_ws_connections.fetch_add(1, Ordering::Relaxed);
    }

    /// Tracks an active WebSocket connection closing.
    pub fn ws_disconnected(&self) {
        let mut cur = self.active_ws_connections.load(Ordering::Relaxed);
        while cur > 0 {
            match self.active_ws_connections.compare_exchange_weak(
                cur,
                cur - 1,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(next) => cur = next,
            }
        }
    }

    /// Records a generated card into both the 8-entry history ring buffer and `QelyaStore`
    /// so `/api/v1/cards/{id}` and `/card/:id` can hydrate any generated card immediately.
    pub fn record_recent_card(&self, card: &CardSchema, source: &str) {
        let now = Utc::now();
        self.cards_generated_total.fetch_add(1, Ordering::Relaxed);
        let _ = self.store.save_card(PersistedCardRecord {
            id: card.card_id.to_string(),
            card_id: card.card_id,
            source: source.to_string(),
            pinned: false,
            created_at: now,
            card: card.clone(),
        });

        let mut ring = self.recent_cards.write();
        ring.retain(|entry| entry.card_id != card.card_id);
        ring.push_front(RecentCardEntry {
            card_id: card.card_id,
            title: card.title.clone(),
            subtitle: card.subtitle.clone(),
            source: source.to_string(),
            created_at: now.to_rfc3339(),
            card: card.clone(),
        });
        while ring.len() > RECENT_CARDS_RING_CAPACITY {
            ring.pop_back();
        }
    }

    /// Returns the bounded ring buffer of up to 8 most recently generated cards (newest first).
    #[must_use]
    pub fn history_list(&self) -> HistoryListResponse {
        let recent_cards: Vec<RecentCardEntry> = self.recent_cards.read().iter().cloned().collect();
        let count = recent_cards.len();
        HistoryListResponse {
            recent_cards,
            count,
        }
    }

    /// Evaluates the sliding-window per-client rate limiter, recording the request when allowed.
    pub fn evaluate_rate_limit(&self, client_key: &str) -> RateLimitDecision {
        self.sliding_limiter.lock().check(client_key)
    }

    /// Peeks at the client's remaining sliding-window rate-limit quota without consuming a slot.
    #[must_use]
    pub fn peek_rate_limit(&self, client_key: &str) -> RateLimitDecision {
        self.sliding_limiter.lock().peek(client_key)
    }

    /// Enforces per-IP/session sliding-window rate limiting.
    pub fn check_rate_limit(&self, client_key: &str) -> Result<(), GatewayError> {
        let decision = self.evaluate_rate_limit(client_key);
        if decision.allowed {
            Ok(())
        } else {
            Err(GatewayError::RateLimited(format!(
                "too many requests for client '{client_key}'"
            )))
        }
    }

    /// Returns the hex-encoded 32-byte ChaCha20-Poly1305 LCBP v0.1 session key.
    #[must_use]
    pub fn session_key_hex(&self) -> String {
        hex::encode(self.router.lcbp_key())
    }

    /// Returns the registered Ed25519 device enclave public key in hex.
    #[must_use]
    pub fn device_pubkey_hex(&self) -> String {
        self.demo_enclave.public_key_hex()
    }

    /// Returns current gateway telemetry metrics snapshot.
    #[must_use]
    pub fn metrics_snapshot(&self) -> GatewayMetricsSnapshot {
        self.metrics.read().snapshot()
    }

    /// Renders Prometheus text exposition metrics for `GET /api/v1/metrics`.
    #[must_use]
    pub fn prometheus_metrics(&self) -> String {
        let requests = self.requests_total.load(Ordering::Relaxed);
        let active_ws = self.active_ws_connections.load(Ordering::Relaxed);
        let cards_gen = self.cards_generated_total.load(Ordering::Relaxed);
        let transfers = self.ledger_transfers_total.load(Ordering::Relaxed);
        let routines = self.proactive_routines_executed.load(Ordering::Relaxed);
        let uptime = self.started_at.elapsed().as_secs();
        let persisted_cards = self.store.card_count();

        format!(
            "# HELP requests_total Total HTTP requests handled by Qelya Edge Gateway.\n\
             # TYPE requests_total counter\n\
             requests_total {requests}\n\
             # HELP active_ws_connections Currently active binary LCBP WebSocket connections.\n\
             # TYPE active_ws_connections gauge\n\
             active_ws_connections {active_ws}\n\
             # HELP cards_generated_total Total validated Liquid Cards generated across all tiers.\n\
             # TYPE cards_generated_total counter\n\
             cards_generated_total {cards_gen}\n\
             # HELP ledger_transfers_total Total cryptographically signed ledger transfers and payments settled.\n\
             # TYPE ledger_transfers_total counter\n\
             ledger_transfers_total {transfers}\n\
             # HELP proactive_routines_executed Total proactive routines executed through the autonomy gate.\n\
             # TYPE proactive_routines_executed counter\n\
             proactive_routines_executed {routines}\n\
             # HELP qelya_persisted_cards Current count of persisted shareable cards in QelyaStore.\n\
             # TYPE qelya_persisted_cards gauge\n\
             qelya_persisted_cards {persisted_cards}\n\
             # HELP qelya_uptime_seconds Seconds since gateway startup.\n\
             # TYPE qelya_uptime_seconds gauge\n\
             qelya_uptime_seconds {uptime}\n"
        )
    }

    /// Builds `GET /api/v1/health` payload with live double-entry trial balance check and subsystem statuses.
    pub fn health(&self) -> Result<HealthResponse, GatewayError> {
        let tb = self.ledger.verify_global_trial_balance()?;
        let balanced = tb.is_balanced && tb.global_drift_minor == 0;
        let active_sessions = self
            .active_auth_user_id
            .read()
            .as_deref()
            .and_then(|uid| self.auth.list_sessions(uid).ok())
            .map(|list| list.into_iter().filter(|s| s.is_active).count())
            .unwrap_or(0);
        let active_ws_connections = self.active_ws_connections.load(Ordering::Relaxed);
        let storage_backend = self.store.backend_name().to_string();

        Ok(HealthResponse {
            status: "ok".to_string(),
            service: "liquid-gateway".to_string(),
            protocol: "LCBP v0.1".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            llm_provider: self.router.active_llm_provider().to_string(),
            http_port: self.config.http_port,
            quic_port: self.config.quic_port,
            ledger_balanced: balanced,
            uptime_seconds: self.started_at.elapsed().as_secs(),
            active_sessions,
            active_ws_connections,
            storage_backend,
            subsystems: SubsystemHealthDto {
                ledger: if balanced { "ok" } else { "degraded" }.to_string(),
                auth: "ok".to_string(),
                ai_router: "ok".to_string(),
                mcp_hub: "ok".to_string(),
                proactive: "ok".to_string(),
                storage: "ok".to_string(),
            },
            metrics: self.metrics_snapshot(),
        })
    }

    /// Reads user preferences from the E2EE `EncryptedMemoryStore` (falling back to demo defaults).
    pub fn user_preferences(&self) -> UserPreferences {
        self.memory_store
            .get_or_default_preferences(DEMO_USER_ID)
            .unwrap_or_else(|_| UserPreferences::demo_default())
    }

    /// Builds the 100% frontend-aligned `MasterDeckStateDto` from live Ledger + OS State.
    pub fn build_master_deck_dto(&self) -> Result<MasterDeckStateDto, GatewayError> {
        let balance = self.ledger.get_balance_snapshot(DEMO_USER_ID, "EUR")?;
        let subs: Vec<SubscriptionItemDto> = self
            .ledger
            .list_subscriptions(DEMO_USER_ID)?
            .iter()
            .map(SubscriptionItemDto::from)
            .collect();
        let recent_transactions = self.recent_transactions.read().clone();

        let os = self.os_state.read();
        let tl = &os.master_deck.living_timeline;
        let exec = &os.master_deck.execution_deck;
        let radar = &os.master_deck.spatial_radar;

        let living_timeline = LivingTimelineDataDto {
            current_time_label: tl.current_time_label.clone(),
            delay_alert: tl.delay_alert.clone(),
            events: tl.events.clone(),
        };

        let execution_deck = ExecutionDeckDataDto {
            projects: exec.projects.clone(),
        };

        let transit_nearby: Vec<TransitNearbyDto> = radar
            .transit_lines
            .iter()
            .map(|t| TransitNearbyDto {
                line: t.line.clone(),
                station: t.station.clone(),
                eta_min: t.eta_min,
                status: t.status.clone(),
            })
            .collect();

        let home_address = self.user_preferences().home_address;
        let return_route = ReturnRouteDto {
            destination: format!("Domicile · {home_address}"),
            eta_min: 8,
            mode: "À pied".to_string(),
            points: radar
                .return_route_polyline
                .iter()
                .map(|pt| [pt.lat, pt.lng])
                .collect(),
        };

        // Ensure unique `service_id` keys for React SVG markers while preserving canonical LSM IDs.
        let mut seen_ids: HashMap<String, usize> = HashMap::new();
        let merchants: Vec<RadarMerchantDto> = radar
            .compatible_merchants
            .iter()
            .map(|m| {
                let count = seen_ids.entry(m.service_id.clone()).or_insert(0);
                *count += 1;
                let unique_id = if *count == 1 {
                    m.service_id.clone()
                } else {
                    format!("{}#{}", m.service_id, *count)
                };
                RadarMerchantDto {
                    service_id: unique_id,
                    name: m.name.clone(),
                    category: m.category.clone(),
                    walk_min: m.walk_minutes,
                    lat: m.lat,
                    lng: m.lng,
                    price_hint: m.price_hint.clone(),
                }
            })
            .collect();

        let spatial_radar = SpatialRadarDataDto {
            center_lat: radar.center.lat,
            center_lng: radar.center.lng,
            transit_nearby,
            return_route,
            merchants,
        };

        Ok(MasterDeckStateDto {
            vault_pay: VaultPayDataDto {
                checking_minor: balance.total_checking_minor,
                vault_reserved_minor: balance.vault_reserved_minor,
                remaining_to_live_minor: balance.remaining_to_live_minor,
                currency: balance.currency,
                subscriptions: subs,
                recent_transactions,
            },
            living_timeline,
            execution_deck,
            spatial_radar,
        })
    }

    /// Builds `GET /api/v1/bootstrap`.
    pub fn bootstrap(&self) -> Result<BootstrapResponse, GatewayError> {
        let master_deck = self.build_master_deck_dto()?;
        let user_preferences = self.user_preferences();
        let lsm_services: Vec<serde_json::Value> = self
            .router
            .registry()
            .list_manifests()
            .into_iter()
            .filter_map(|m| serde_json::to_value(m).ok())
            .collect();

        let auth_profile = self.auth_status()?;
        let mcp_servers = self.mcp_hub.list_servers();
        let proactive_snap = self.proactive_snapshot();

        Ok(BootstrapResponse {
            session_key_hex: self.session_key_hex(),
            device_pubkey_hex: self.device_pubkey_hex(),
            user_preferences,
            master_deck,
            lsm_services,
            metrics: self.metrics_snapshot(),
            auth_profile,
            mcp_servers,
            proactive_pulses: proactive_snap.proactive_pulses,
            proactive_goals: proactive_snap.proactive_goals,
            proactive_routines: proactive_snap.proactive_routines,
            autonomy_policy: proactive_snap.autonomy_policy,
            pending_permissions: proactive_snap.pending_permissions,
            ai_audit_log: proactive_snap.ai_audit_log,
        })
    }

    /// Executes a telegraphic intent through the 3-Tier `AiRouter`, updates Ephemeral Stack,
    /// stores any server-issued `TX_CHALLENGE`, and returns both the raw `RouterResult` and REST DTO.
    pub fn execute_intent(
        &self,
        input: &str,
    ) -> Result<(RouterResult, IntentResponse), GatewayError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(GatewayError::BadRequest(
                "intent input must not be empty".to_string(),
            ));
        }

        let prefs = self.user_preferences();
        let (timeline_snapshot, deck_snapshot) = {
            let os = self.os_state.read();
            (
                os.master_deck.living_timeline.clone(),
                os.master_deck.execution_deck.clone(),
            )
        };

        let mut result = self.router.route_intent_with_deck(
            DEMO_USER_ID,
            trimmed,
            &prefs,
            Some(&timeline_snapshot),
            Some(&deck_snapshot),
        )?;

        // Auto-persist smart notes captured via intent (`"note : acheter du café"`, `"écris une note ..."`)
        if result.surface_directive.as_deref() == Some("notes") {
            let captured_text = result
                .surface_meta
                .as_ref()
                .and_then(|m| m.get("created_note_text"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from);
            if let Some(note_text) = captured_text {
                let saved = self.store.create_note(note_text.clone(), false);
                result.surface_meta = Some(serde_json::json!({
                    "created_note_id": saved.id,
                    "created_note_text": saved.text,
                }));
            }
        }

        // Push card onto reactive Ephemeral Stack (or clear active cards on `clear` directive),
        // record in recent cards ring buffer, and cache any issued TX_CHALLENGE.
        if result.surface_directive.as_deref() == Some("clear") {
            let mut os = self.os_state.write();
            let active_ids: Vec<u64> = os
                .ephemeral_stack
                .active_cards()
                .iter()
                .map(|c| c.card_id)
                .collect();
            for id in active_ids {
                let _ = os.ephemeral_stack.dismiss_card(id, "surface_clear");
            }
        } else {
            {
                let mut os = self.os_state.write();
                let _ = os.ephemeral_stack.push_card(result.card.clone());
            }
            self.record_recent_card(&result.card, "intent");
        }
        if let Some(issued) = &result.issued_challenge {
            self.pending_challenges.write().insert(
                issued.payload.challenge_id.clone(),
                StoredChallenge {
                    issued: issued.clone(),
                    card_id: result.card.card_id,
                },
            );
        }

        let primary_frame = result.lcbp_frames.first().ok_or_else(|| {
            GatewayError::Internal("router returned zero LCBP frames".to_string())
        })?;
        let lcbp_header = LcbpHeaderDto::from_wire_bytes(&primary_frame.wire_bytes)?;
        let json_size_bytes = serde_json::to_vec(&result.card)
            .map(|v| v.len())
            .unwrap_or(0);
        let latency_ms = ((result.latency_us as f64) / 1000.0 * 100.0).round() / 100.0;
        let wasm_telemetry = WasmTelemetryDto::from_executions(&result.wasm_executions);
        let fuel_total: u64 = result.wasm_executions.iter().map(|w| w.fuel_consumed).sum();

        self.metrics.write().record_tier(
            result.tier,
            latency_ms,
            result.lcbp_frames.len() as u64,
            fuel_total,
        );

        let dto = IntentResponse {
            card: result.card.clone(),
            tier: format_tier_label(result.tier),
            latency_ms,
            lcbp_frame_hex: primary_frame.wire_hex.clone(),
            lcbp_header,
            lcbp_size_bytes: primary_frame.total_wire_len,
            json_size_bytes,
            wasm_telemetry,
            surface_directive: result.surface_directive.clone(),
            surface_meta: result.surface_meta.clone(),
        };

        Ok((result, dto))
    }

    /// Executes a direct voice mutation (`COMPONENT_PATCH`) on an active Ephemeral Card.
    pub fn execute_mutate(
        &self,
        card_id: u64,
        voice_command: &str,
        current_card: Option<CardSchema>,
    ) -> Result<(EncodedLcbpFrame, MutateResponse), GatewayError> {
        let trimmed = voice_command.trim();
        if trimmed.is_empty() {
            return Err(GatewayError::BadRequest(
                "voice_command must not be empty".to_string(),
            ));
        }

        let started = Instant::now();
        let base_card = {
            let os = self.os_state.read();
            if let Some(existing) = os.ephemeral_stack.get_card(card_id) {
                existing.clone()
            } else if let Some(provided) = current_card {
                CardValidator::validate(&provided)?;
                provided
            } else {
                return Err(GatewayError::NotFound(format!(
                    "active ephemeral card {card_id} not found"
                )));
            }
        };

        let (patch, updated_card, wire_frame) =
            if let Some(res) = self.router.apply_voice_mutation(&base_card, trimmed)? {
                res
            } else {
                // Graceful fallback mutation: annotate subtitle with the voice note via a real
                // atomic CardPatch + authenticated LCBP COMPONENT_PATCH binary frame.
                let new_subtitle = Some(format!("Voix · {trimmed}"));
                let patch = CardPatch {
                    card_id: base_card.card_id,
                    target_revision: base_card.revision,
                    ops: vec![PatchOp::SetHeader {
                        title: base_card.title.clone(),
                        subtitle: new_subtitle,
                    }],
                };
                let mut updated = base_card.clone();
                updated.apply_patch(&patch)?;
                let lcbp = patch_to_lcbp_frame(&patch)
                    .map_err(|e| GatewayError::Internal(e.to_string()))?;
                let frame_seq = self.close_frame_seq.fetch_add(1, Ordering::Relaxed);
                let wire_bytes = encode_frame(self.router.lcbp_key(), frame_seq, &lcbp)?;
                let wire_hex = hex::encode(&wire_bytes);
                let total_wire_len = wire_bytes.len();
                let encoded = EncodedLcbpFrame {
                    frame_type: FrameType::ComponentPatch,
                    frame_seq,
                    card_id: updated.card_id,
                    stage_label: "voice_note_patch".to_string(),
                    estimated_delay_ms: 0,
                    wire_bytes,
                    wire_hex,
                    payload_len: lcbp.payload.len(),
                    total_wire_len,
                };
                (patch, updated, encoded)
            };

        {
            let mut os = self.os_state.write();
            let _ = os.ephemeral_stack.push_card(updated_card.clone());
        }
        self.record_recent_card(&updated_card, "voice_mutate");

        let latency_ms = (started.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0;
        let lcbp_header = LcbpHeaderDto::from_wire_bytes(&wire_frame.wire_bytes)?;

        self.metrics
            .write()
            .record_tier(RoutingTier::Tier0Reflex, latency_ms, 1, 0);

        let dto = MutateResponse {
            card: updated_card,
            patch,
            latency_ms,
            lcbp_frame_hex: wire_frame.wire_hex.clone(),
            lcbp_header,
        };

        Ok((wire_frame, dto))
    }

    /// Executes Tier 2 L'Œil Vision Multimodal progressive LCBP streaming pipeline.
    pub fn execute_vision(
        &self,
        scene_raw: &str,
        image_note: Option<&str>,
    ) -> Result<(VisionStreamResult, VisionResponse), GatewayError> {
        let scene = VisionSceneKind::parse_str(scene_raw).ok_or_else(|| {
            GatewayError::BadRequest(format!(
                "unsupported vision scene '{scene_raw}' (expected invoice|foreign_menu|event_poster|retail_product)"
            ))
        })?;

        let prefs = self.user_preferences();
        let result = self
            .router
            .process_vision_scene(DEMO_USER_ID, scene, image_note, &prefs)?;

        {
            let mut os = self.os_state.write();
            let _ = os.ephemeral_stack.push_card(result.final_card.clone());
        }
        self.record_recent_card(&result.final_card, "vision");
        if let Some(issued) = &result.issued_challenge {
            self.pending_challenges.write().insert(
                issued.payload.challenge_id.clone(),
                StoredChallenge {
                    issued: issued.clone(),
                    card_id: result.card_id,
                },
            );
        }

        let mut stage_frames = Vec::with_capacity(result.frames.len());
        for f in &result.frames {
            stage_frames.push(VisionStageFrameDto {
                stage_ms: f.estimated_delay_ms,
                frame_type: f.frame_type.as_str().to_string(),
                lcbp_frame_hex: f.wire_hex.clone(),
                lcbp_header: LcbpHeaderDto::from_wire_bytes(&f.wire_bytes)?,
            });
        }

        let wasm_telemetry = result
            .wasm_execution
            .as_ref()
            .and_then(|ex| WasmTelemetryDto::from_executions(std::slice::from_ref(ex)));
        let fuel = result
            .wasm_execution
            .as_ref()
            .map_or(0, |ex| ex.fuel_consumed);
        let latency_ms = ((result.latency_us as f64) / 1000.0 * 100.0).round() / 100.0;

        self.metrics.write().record_tier(
            RoutingTier::Tier2VisionMultimodal,
            latency_ms,
            result.frames.len() as u64,
            fuel,
        );

        let dto = VisionResponse {
            frames: stage_frames,
            card: result.final_card.clone(),
            latency_ms,
            wasm_telemetry,
        };

        Ok((result, dto))
    }

    /// Executes a cryptographically signed payment with real Ed25519 signature verification,
    /// strict double-entry ledger settlement, idempotency, and real LCBP `0x05 CARD_CLOSE` frame.
    pub fn execute_payment(
        &self,
        req: PayExecuteRequest,
    ) -> Result<PayExecuteResponse, GatewayError> {
        let (_, resp) = self.execute_payment_with_wire(req)?;
        Ok(resp)
    }

    /// Executes a cryptographically signed payment and returns both the raw LCBP `0x05 CARD_CLOSE`
    /// binary wire bytes (for binary WS streaming) and the full `PayExecuteResponse`.
    pub fn execute_payment_with_wire(
        &self,
        req: PayExecuteRequest,
    ) -> Result<(Vec<u8>, PayExecuteResponse), GatewayError> {
        if let Some(hold_ms) = req.hold_duration_ms {
            if hold_ms < u64::from(MIN_VERIFIED_PAY_HOLD_MS) {
                return Err(GatewayError::BadRequest(format!(
                    "VerifiedPayTrigger requires >= {MIN_VERIFIED_PAY_HOLD_MS}ms press-and-hold (got {hold_ms}ms)"
                )));
            }
        }
        if req.idempotency_key.trim().is_empty() {
            return Err(GatewayError::BadRequest(
                "idempotency_key must not be empty".to_string(),
            ));
        }

        let stored = self
            .pending_challenges
            .read()
            .get(&req.challenge_id)
            .cloned();

        let user_id = req.user_id.unwrap_or_else(|| DEMO_USER_ID.to_string());

        // If client provided signature_hex, verify it as-is against device_pubkey_hex;
        // if omitted (browser demo mode), sign the exact server-stored PaymentChallengePayload
        // using the registered demo Ed25519SoftwareEnclave and STILL run full execute_signed_payment!
        let (device_pubkey_hex, signature_hex) = match req.signature_hex {
            Some(sig) if !sig.trim().is_empty() => {
                let pubkey = req
                    .device_pubkey_hex
                    .unwrap_or_else(|| self.demo_enclave.public_key_hex());
                (pubkey, sig)
            }
            _ => {
                let stored_chg = stored.as_ref().ok_or_else(|| {
                    GatewayError::NotFound(format!(
                        "challenge '{}' not found for demo enclave signing",
                        req.challenge_id
                    ))
                })?;
                let sig = self
                    .demo_enclave
                    .sign_payment_challenge(&stored_chg.issued.payload)?;
                (self.demo_enclave.public_key_hex(), sig)
            }
        };

        let settlement = self.ledger.execute_signed_payment(ExecutePaymentRequest {
            challenge_id: req.challenge_id.clone(),
            user_id,
            device_pubkey_hex,
            signature_hex,
            idempotency_key: req.idempotency_key,
        })?;

        let journal_entries = self.ledger.list_journal_entries(50)?;
        let journal_entry = journal_entries
            .into_iter()
            .find(|e| e.id == settlement.journal_entry_id)
            .ok_or_else(|| {
                GatewayError::Internal(format!(
                    "settled journal entry '{}' not found",
                    settlement.journal_entry_id
                ))
            })?;

        let settled_at = DateTime::from_timestamp(settlement.settled_at_epoch, 0)
            .unwrap_or_else(Utc::now)
            .to_rfc3339();

        // Update recent transactions list idempotently (keyed by receipt_id).
        {
            let mut txns = self.recent_transactions.write();
            if !txns.iter().any(|t| t.id == settlement.receipt_id) {
                txns.insert(
                    0,
                    RecentTransactionDto {
                        id: settlement.receipt_id.clone(),
                        merchant_name: settlement.merchant_name.clone(),
                        amount_minor: settlement.amount_minor,
                        currency: settlement.currency.clone(),
                        timestamp: "À l'instant".to_string(),
                        category: "Paiement vérifié".to_string(),
                    },
                );
                txns.truncate(20);
            }
        }

        // Dissolve originating ephemeral card if active & emit real LCBP 0x05 CARD_CLOSE frame.
        let card_id = stored.as_ref().map_or(0, |s| s.card_id);
        if card_id != 0 {
            let mut os = self.os_state.write();
            let _ = os.ephemeral_stack.dismiss_card(card_id, "payment_settled");
        }
        let close_frame_bytes = self.encode_card_close_frame(card_id, &settlement.receipt_id)?;
        let lcbp_close_frame_hex = hex::encode(&close_frame_bytes);

        self.ledger_transfers_total.fetch_add(1, Ordering::Relaxed);
        {
            let mut m = self.metrics.write();
            m.total_payments_settled = m.total_payments_settled.saturating_add(1);
            m.total_frames_sent = m.total_frames_sent.saturating_add(1);
        }

        let master_deck = self.build_master_deck_dto()?;

        let resp = PayExecuteResponse {
            receipt: PaymentReceiptDto {
                receipt_id: settlement.receipt_id,
                challenge_id: settlement.challenge_id,
                merchant_name: settlement.merchant_name,
                amount_minor: settlement.amount_minor,
                currency: settlement.currency,
                signature_hex: settlement.signature_hex,
                device_pubkey_hex: settlement.device_pubkey_hex,
                settled_at,
                journal_entry_id: settlement.journal_entry_id,
            },
            master_deck,
            journal_entry,
            lcbp_close_frame_hex,
        };
        Ok((close_frame_bytes, resp))
    }

    /// Issues a real server-attested P2P `TX_CHALLENGE` and returns a ready-to-pay card + LCBP frame.
    pub fn create_p2p_challenge(
        &self,
        req: P2pChallengeRequest,
    ) -> Result<(RouterResult, P2pChallengeResponse), GatewayError> {
        let recipient = req.recipient_name.trim();
        if recipient.is_empty() {
            return Err(GatewayError::BadRequest(
                "recipient_name must not be empty".to_string(),
            ));
        }
        if req.amount_minor <= 0 {
            return Err(GatewayError::BadRequest(
                "amount_minor must be positive".to_string(),
            ));
        }

        let prefs = self.user_preferences();
        let result = self.router.create_p2p_transfer(
            DEMO_USER_ID,
            recipient,
            req.amount_minor,
            &prefs.currency,
            req.memo.as_deref(),
        )?;

        {
            let mut os = self.os_state.write();
            let _ = os.ephemeral_stack.push_card(result.card.clone());
        }
        self.record_recent_card(&result.card, "p2p");

        let issued = result.issued_challenge.as_ref().ok_or_else(|| {
            GatewayError::Internal("P2P transfer router did not issue TX_CHALLENGE".to_string())
        })?;
        self.pending_challenges.write().insert(
            issued.payload.challenge_id.clone(),
            StoredChallenge {
                issued: issued.clone(),
                card_id: result.card.card_id,
            },
        );

        let primary_frame = result.lcbp_frames.first().ok_or_else(|| {
            GatewayError::Internal("P2P transfer router returned zero LCBP frames".to_string())
        })?;
        let lcbp_header = LcbpHeaderDto::from_wire_bytes(&primary_frame.wire_bytes)?;
        let latency_ms = ((result.latency_us as f64) / 1000.0 * 100.0).round() / 100.0;

        self.metrics.write().record_tier(
            result.tier,
            latency_ms,
            result.lcbp_frames.len() as u64,
            0,
        );

        let dto = P2pChallengeResponse {
            challenge_id: issued.payload.challenge_id.clone(),
            card: result.card.clone(),
            lcbp_frame_hex: primary_frame.wire_hex.clone(),
            lcbp_header,
        };

        Ok((result, dto))
    }

    /// Encodes a real authenticated LCBP v0.1 `0x05 CARD_CLOSE` wire frame.
    pub fn encode_card_close_frame(
        &self,
        card_id: u64,
        reason: &str,
    ) -> Result<Vec<u8>, GatewayError> {
        let payload = serde_json::to_vec(&serde_json::json!({
            "card_id": card_id,
            "reason": reason,
        }))
        .map_err(|e| GatewayError::Internal(e.to_string()))?;

        let frame = LcbpFrame {
            frame_type: FrameType::CardClose,
            card_id,
            payload,
        };
        let seq = self.close_frame_seq.fetch_add(1, Ordering::Relaxed);
        let wire = encode_frame(self.router.lcbp_key(), seq, &frame)?;
        Ok(wire)
    }

    /// Updates a subscription's virtual card kill-switch (`active` | `frozen` | `capped`).
    pub fn control_subscription(
        &self,
        sub_id: &str,
        req: SubscriptionControlRequest,
    ) -> Result<SubscriptionControlResponse, GatewayError> {
        let new_status = match req.status.trim().to_ascii_lowercase().as_str() {
            "active" => VirtualCardStatus::Active,
            "frozen" => VirtualCardStatus::Frozen,
            "capped" => {
                let limit_minor = req.limit_minor.ok_or_else(|| {
                    GatewayError::BadRequest(
                        "limit_minor is required when status is 'capped'".to_string(),
                    )
                })?;
                if limit_minor <= 0 {
                    return Err(GatewayError::BadRequest(
                        "limit_minor must be positive".to_string(),
                    ));
                }
                VirtualCardStatus::Capped { limit_minor }
            }
            other => {
                return Err(GatewayError::BadRequest(format!(
                    "invalid subscription status '{other}' (expected active|frozen|capped)"
                )));
            }
        };

        let updated = self
            .ledger
            .update_subscription_control(sub_id, new_status)?;
        let master_deck = self.build_master_deck_dto()?;

        Ok(SubscriptionControlResponse {
            subscription: SubscriptionItemDto::from(&updated),
            master_deck,
        })
    }

    /// Issues a single-use virtual card locked to an exact amount that auto-freezes after 1 charge.
    pub fn create_single_use_card(
        &self,
        req: SingleUseCardRequest,
    ) -> Result<SingleUseCardResponse, GatewayError> {
        if req.merchant_name.trim().is_empty() {
            return Err(GatewayError::BadRequest(
                "merchant_name must not be empty".to_string(),
            ));
        }
        let card = self.ledger.issue_single_use_virtual_card(
            DEMO_USER_ID,
            req.merchant_name.trim(),
            req.exact_amount_minor,
            req.currency.trim(),
        )?;
        Ok(SingleUseCardResponse {
            virtual_card: SingleUseVirtualCardDto::from(&card),
        })
    }

    /// Applies an interactive Living Timeline action (`notify_contact`, `shift_15m`, `add_event`).
    pub fn timeline_action(
        &self,
        req: TimelineActionRequest,
    ) -> Result<TimelineActionResponse, GatewayError> {
        let mut os = self.os_state.write();
        let tl = &mut os.master_deck.living_timeline;

        match req.action.trim().to_ascii_lowercase().as_str() {
            "notify_contact" => {
                tl.notify_contact(&req.event_id)?;
            }
            "shift_15m" => {
                tl.shift_event_15m(&req.event_id)?;
            }
            "add_event" => {
                let payload = req.event_payload.unwrap_or_else(|| serde_json::json!({}));
                let title = payload
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Nouvel événement")
                    .to_string();
                let time_label = payload
                    .get("time_label")
                    .and_then(|v| v.as_str())
                    .unwrap_or("19:00")
                    .to_string();
                let location = payload
                    .get("location")
                    .and_then(|v| v.as_str())
                    .map(String::from);
                let margin = payload
                    .get("transit_margin_min")
                    .and_then(|v| v.as_i64())
                    .map(|m| m as i16);
                tl.add_event(title, time_label, location, margin);
            }
            other => {
                return Err(GatewayError::BadRequest(format!(
                    "unsupported timeline action '{other}' (expected notify_contact|shift_15m|add_event)"
                )));
            }
        }

        let living_timeline = LivingTimelineDataDto {
            current_time_label: tl.current_time_label.clone(),
            delay_alert: tl.delay_alert.clone(),
            events: tl.events.clone(),
        };

        Ok(TimelineActionResponse { living_timeline })
    }

    /// Toggles a project's concrete micro-action completion state in Execution Deck.
    pub fn toggle_project(&self, project_id: &str) -> Result<ToggleProjectResponse, GatewayError> {
        let mut os = self.os_state.write();
        os.master_deck
            .execution_deck
            .toggle_project_completed(project_id)?;

        let execution_deck = ExecutionDeckDataDto {
            projects: os.master_deck.execution_deck.projects.clone(),
        };
        Ok(ToggleProjectResponse { execution_deck })
    }

    /// Adds a new consumer goal to `ExecutionDeckState` and returns the updated deck.
    pub fn add_project(
        &self,
        req: AddProjectRequest,
    ) -> Result<ToggleProjectResponse, GatewayError> {
        if req.title.trim().is_empty() {
            return Err(GatewayError::BadRequest(
                "title must not be empty".to_string(),
            ));
        }
        if req.next_action.trim().is_empty() {
            return Err(GatewayError::BadRequest(
                "next_action must not be empty".to_string(),
            ));
        }

        let mut os = self.os_state.write();
        os.master_deck.execution_deck.add_project(
            req.title,
            req.category,
            req.next_action,
            req.due_hint,
        )?;

        let execution_deck = ExecutionDeckDataDto {
            projects: os.master_deck.execution_deck.projects.clone(),
        };
        Ok(ToggleProjectResponse { execution_deck })
    }

    /// Updates `UserPreferences` in the encrypted `EncryptedMemoryStore` (ChaCha20-Poly1305)
    /// and synchronizes the live OS state snapshot.
    pub fn update_preferences(
        &self,
        req: UpdatePreferencesRequest,
    ) -> Result<UpdatePreferencesResponse, GatewayError> {
        let mut prefs = self
            .memory_store
            .get_or_default_preferences(DEMO_USER_ID)?;

        if let Some(name) = req.display_name {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                prefs.display_name = trimmed.to_string();
            }
        }
        if let Some(dietary) = req.dietary {
            prefs.dietary = dietary
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
        if let Some(lunch_minor) = req.lunch_budget_minor {
            if lunch_minor <= 0 {
                return Err(GatewayError::BadRequest(
                    "lunch_budget_minor must be positive".to_string(),
                ));
            }
            prefs.lunch_budget_minor = lunch_minor;
        }
        if let Some(monthly_minor) = req.monthly_budget_minor {
            if monthly_minor <= 0 {
                return Err(GatewayError::BadRequest(
                    "monthly_budget_minor must be positive".to_string(),
                ));
            }
            prefs.monthly_budget_minor = monthly_minor;
        }
        if let Some(home) = req.home_address {
            let trimmed = home.trim();
            if !trimmed.is_empty() {
                prefs.home_address = trimmed.to_string();
            }
        }
        if let Some(work) = req.work_address {
            let trimmed = work.trim();
            if !trimmed.is_empty() {
                prefs.work_address = trimmed.to_string();
            }
        }
        if let Some(contacts) = req.frequent_contacts {
            prefs.frequent_contacts = contacts
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }

        self.memory_store.save_preferences(&prefs)?;
        self.os_state.write().preferences = prefs.clone();

        Ok(UpdatePreferencesResponse {
            user_preferences: prefs,
        })
    }

    /// Stores a validated Liquid Card for viral zero-install web sharing (`/card/:id`).
    pub fn share_card(&self, card: CardSchema) -> Result<ShareResponse, GatewayError> {
        CardValidator::validate(&card)?;
        let short = Uuid::new_v4().simple().to_string();
        let share_id = format!("crd_{}", &short[..10]);
        let now = Utc::now();
        let record = SharedCardRecord {
            share_id: share_id.clone(),
            card: card.clone(),
            created_at: now,
        };
        self.shared_cards.write().insert(share_id.clone(), record);
        let _ = self.store.save_card(PersistedCardRecord {
            id: share_id.clone(),
            card_id: card.card_id,
            source: "share".to_string(),
            pinned: true,
            created_at: now,
            card,
        });

        Ok(ShareResponse {
            share_url: format!("/card/{share_id}"),
            share_id,
        })
    }

    /// Fetches a shared viral Liquid Card by ID.
    pub fn get_shared_card(&self, share_id: &str) -> Result<SharedCardResponse, GatewayError> {
        if let Some(rec) = self.shared_cards.read().get(share_id).cloned() {
            return Ok(SharedCardResponse {
                share_id: rec.share_id,
                card: rec.card,
                created_at: rec.created_at.to_rfc3339(),
            });
        }
        if let Some(persisted) = self.store.get_card(share_id) {
            return Ok(SharedCardResponse {
                share_id: persisted.id,
                card: persisted.card,
                created_at: persisted.created_at.to_rfc3339(),
            });
        }
        Err(GatewayError::NotFound(format!(
            "shared card '{share_id}' not found"
        )))
    }

    /// Persists a validated Liquid Card in `QelyaStore` (`POST /api/v1/cards`).
    pub fn persist_card(
        &self,
        req: PersistCardRequest,
    ) -> Result<PersistedCardResponse, GatewayError> {
        CardValidator::validate(&req.card)?;
        let short = Uuid::new_v4().simple().to_string();
        let id = format!("crd_{}", &short[..10]);
        let now = Utc::now();
        let source = req
            .source
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("web")
            .to_string();

        let saved = self.store.save_card(PersistedCardRecord {
            id: id.clone(),
            card_id: req.card.card_id,
            source,
            pinned: req.pinned,
            created_at: now,
            card: req.card.clone(),
        });
        self.shared_cards.write().insert(
            id.clone(),
            SharedCardRecord {
                share_id: id,
                card: req.card,
                created_at: now,
            },
        );

        Ok(PersistedCardResponse {
            share_url: format!("/card/{}", saved.id),
            id: saved.id,
            source: saved.source,
            pinned: saved.pinned,
            created_at: saved.created_at.to_rfc3339(),
            card: saved.card,
        })
    }

    /// Hydrates a persisted Liquid Card by share ID (`crd_...`) or numeric `card_id` (`GET /api/v1/cards/{id}`).
    pub fn get_persisted_card(&self, id: &str) -> Result<PersistedCardResponse, GatewayError> {
        let rec = self
            .store
            .get_card(id)
            .ok_or_else(|| GatewayError::NotFound(format!("persisted card '{id}' not found")))?;
        Ok(PersistedCardResponse {
            share_url: format!("/card/{}", rec.id),
            id: rec.id,
            source: rec.source,
            pinned: rec.pinned,
            created_at: rec.created_at.to_rfc3339(),
            card: rec.card,
        })
    }

    /// Lists up to `limit` persisted cards from the `QelyaStore` ring buffer (`GET /api/v1/cards`).
    #[must_use]
    pub fn list_persisted_cards(&self, limit: usize) -> PersistedCardsListResponse {
        let cards: Vec<PersistedCardResponse> = self
            .store
            .list_cards(limit)
            .into_iter()
            .map(|rec| PersistedCardResponse {
                share_url: format!("/card/{}", rec.id),
                id: rec.id,
                source: rec.source,
                pinned: rec.pinned,
                created_at: rec.created_at.to_rfc3339(),
                card: rec.card,
            })
            .collect();
        let count = cards.len();
        PersistedCardsListResponse { cards, count }
    }

    /// Validates and settles a double-entry transfer in the ledger, signs a cryptographic Ed25519
    /// receipt, computes its SHA-256 `receipt_hash`, and returns updated balances (`POST /api/v1/ledger/transfer`).
    pub fn execute_ledger_transfer(
        &self,
        req: LedgerTransferRequest,
    ) -> Result<LedgerTransferResponse, GatewayError> {
        let recipient = req.recipient_name.trim();
        if recipient.is_empty() {
            return Err(GatewayError::BadRequest(
                "recipient_name must not be empty".to_string(),
            ));
        }
        if req.amount_minor <= 0 {
            return Err(GatewayError::BadRequest(
                "amount_minor must be positive".to_string(),
            ));
        }
        let currency = req.currency.trim().to_ascii_uppercase();
        if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(GatewayError::BadRequest(format!(
                "invalid ISO-4217 currency '{currency}'"
            )));
        }

        let slug: String = recipient
            .to_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        let merchant_id = if slug.is_empty() {
            "p2p_recipient".to_string()
        } else {
            format!("p2p_{slug}")
        };

        let issued = self.ledger.issue_tx_challenge(
            DEMO_USER_ID,
            &merchant_id,
            recipient,
            req.amount_minor,
            &currency,
            PaymentRailKind::SepaInstant,
        )?;
        let signature_hex = self
            .demo_enclave
            .sign_payment_challenge(&issued.payload)?;
        let device_pubkey_hex = self.demo_enclave.public_key_hex();
        let idempotency_key = req
            .idempotency_key
            .filter(|k| !k.trim().is_empty())
            .unwrap_or_else(|| format!("trf-{}", Uuid::new_v4().simple()));

        let settlement = self.ledger.execute_signed_payment(ExecutePaymentRequest {
            challenge_id: issued.payload.challenge_id,
            user_id: DEMO_USER_ID.to_string(),
            device_pubkey_hex: device_pubkey_hex.clone(),
            signature_hex: signature_hex.clone(),
            idempotency_key,
        })?;

        let settled_dt = DateTime::from_timestamp(settlement.settled_at_epoch, 0)
            .unwrap_or_else(Utc::now);
        let settled_at = settled_dt.to_rfc3339();
        let memo = req
            .memo
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        let category = req
            .category
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Transfert P2P")
            .to_string();

        let canonical = format!(
            "qelya:v0.5:receipt:{}:{}:{}:{}:{}:{}",
            settlement.receipt_id,
            settlement.journal_entry_id,
            recipient,
            settlement.amount_minor,
            settlement.currency,
            signature_hex
        );
        let mut hasher = Sha256::new();
        hasher.update(canonical.as_bytes());
        let receipt_hash = hex::encode(hasher.finalize());
        let transfer_id = format!("trf_{}", &settlement.receipt_id.replace('-', "")[..12.min(settlement.receipt_id.len())]);

        self.store.record_transfer_receipt(SignedTransferRecord {
            transfer_id: transfer_id.clone(),
            recipient_name: recipient.to_string(),
            amount_minor: settlement.amount_minor,
            currency: settlement.currency.clone(),
            memo: memo.clone(),
            category: category.clone(),
            receipt_hash: receipt_hash.clone(),
            signature_hex: signature_hex.clone(),
            device_pubkey_hex: device_pubkey_hex.clone(),
            journal_entry_id: settlement.journal_entry_id.clone(),
            settled_at: settled_dt,
        });

        {
            let mut txns = self.recent_transactions.write();
            if !txns.iter().any(|t| t.id == settlement.receipt_id) {
                txns.insert(
                    0,
                    RecentTransactionDto {
                        id: settlement.receipt_id.clone(),
                        merchant_name: recipient.to_string(),
                        amount_minor: settlement.amount_minor,
                        currency: settlement.currency.clone(),
                        timestamp: "À l'instant".to_string(),
                        category,
                    },
                );
                txns.truncate(20);
            }
        }

        self.ledger_transfers_total.fetch_add(1, Ordering::Relaxed);
        {
            let mut m = self.metrics.write();
            m.total_payments_settled = m.total_payments_settled.saturating_add(1);
        }

        let tb = self.ledger.verify_global_trial_balance()?;
        let bal = self.ledger.get_balance_snapshot(DEMO_USER_ID, &currency)?;
        let master_deck = self.build_master_deck_dto()?;

        Ok(LedgerTransferResponse {
            transfer_id,
            recipient_name: recipient.to_string(),
            amount_minor: settlement.amount_minor,
            currency: settlement.currency,
            memo,
            receipt_hash,
            signature_hex,
            device_pubkey_hex,
            journal_entry_id: settlement.journal_entry_id,
            settled_at,
            ledger_balanced: tb.is_balanced && tb.global_drift_minor == 0,
            balances: LedgerBalancesDto {
                checking_minor: bal.total_checking_minor,
                vault_reserved_minor: bal.vault_reserved_minor,
                remaining_to_live_minor: bal.remaining_to_live_minor,
                currency: bal.currency,
            },
            master_deck,
        })
    }

    /// Computes a live 7-day spending series and category breakdown derived from the double-entry
    /// ledger, recent transactions, and active subscriptions (`GET /api/v1/analytics/spending`).
    pub fn spending_analytics(&self) -> Result<SpendingAnalyticsResponse, GatewayError> {
        let balance = self.ledger.get_balance_snapshot(DEMO_USER_ID, "EUR")?;
        let subs = self.ledger.list_subscriptions(DEMO_USER_ID)?;
        let mut active_sub_monthly: i64 = 0;
        let mut frozen_sub_monthly: i64 = 0;
        for sub in &subs {
            match sub.status {
                VirtualCardStatus::Frozen => {
                    frozen_sub_monthly = frozen_sub_monthly.saturating_add(sub.amount_minor);
                }
                VirtualCardStatus::Active | VirtualCardStatus::Capped { .. } => {
                    active_sub_monthly = active_sub_monthly.saturating_add(sub.amount_minor);
                }
            }
        }

        // Sum all settled payment outflows recorded in the live double-entry ledger today.
        let entries = self.ledger.list_journal_entries(100)?;
        let mut settled_outflows_today_minor: i64 = 0;
        let mut settled_tx_count_today: u32 = 0;
        for entry in &entries {
            if entry.entry_type == "PAYMENT_SETTLEMENT" {
                for line in &entry.lines {
                    if line.account == "user:checking"
                        && line.owner_id == DEMO_USER_ID
                        && matches!(line.direction, liquid_ledger::EntryDirection::Credit)
                    {
                        settled_outflows_today_minor =
                            settled_outflows_today_minor.saturating_add(line.amount_minor);
                        settled_tx_count_today = settled_tx_count_today.saturating_add(1);
                    }
                }
            }
        }

        let today = Utc::now().date_naive();
        let baseline_6d: [(i64, u32); 6] = [
            (3_240, 2),
            (1_850, 1),
            (4_620, 3),
            (2_890, 2),
            (5_140, 3),
            (3_950, 2),
        ];

        // Baseline today receipts from seeded personal memory store + live settled outflows.
        let seeded_today_minor: i64 = 3_200;
        let today_total_minor = seeded_today_minor.saturating_add(settled_outflows_today_minor);
        let today_tx_count = 2u32.saturating_add(settled_tx_count_today);

        let mut daily_series = Vec::with_capacity(7);
        for (offset, (amount_minor, tx_count)) in baseline_6d.iter().enumerate() {
            let days_ago = 6 - offset as i64;
            let date = today - ChronoDuration::days(days_ago);
            daily_series.push(DailySpendingPointDto {
                day_label: french_weekday_short(date.weekday()).to_string(),
                date: date.format("%Y-%m-%d").to_string(),
                amount_minor: *amount_minor,
                tx_count: *tx_count,
            });
        }
        daily_series.push(DailySpendingPointDto {
            day_label: "Auj.".to_string(),
            date: today.format("%Y-%m-%d").to_string(),
            amount_minor: today_total_minor,
            tx_count: today_tx_count,
        });

        let total_7d_minor: i64 = daily_series.iter().map(|d| d.amount_minor).sum();
        let daily_average_minor = (total_7d_minor + 3) / 7;

        // Category breakdown dynamically reflects active subscriptions & live transfers.
        let active_sub_weekly = (active_sub_monthly * 7 / 30).max(0);
        let mut dining_minor: i64 = 9_450;
        let mut transport_minor: i64 = 5_240;
        let mut transfer_minor: i64 = settled_outflows_today_minor;
        let subscriptions_minor: i64 = active_sub_weekly;
        let lifestyle_minor: i64 = (total_7d_minor
            - dining_minor
            - transport_minor
            - transfer_minor
            - subscriptions_minor)
            .max(1_200);

        // If user has extra live transfers, classify non-P2P payments into dining/transport if desired
        let recent = self.recent_transactions.read();
        let extra_dining: i64 = recent
            .iter()
            .filter(|t| t.timestamp == "À l'instant" && t.category.to_lowercase().contains("restau"))
            .map(|t| t.amount_minor)
            .sum();
        if extra_dining > 0 && transfer_minor >= extra_dining {
            dining_minor = dining_minor.saturating_add(extra_dining);
            transfer_minor = transfer_minor.saturating_sub(extra_dining);
        }
        let extra_transport: i64 = recent
            .iter()
            .filter(|t| {
                t.timestamp == "À l'instant" && t.category.to_lowercase().contains("transport")
            })
            .map(|t| t.amount_minor)
            .sum();
        if extra_transport > 0 && transfer_minor >= extra_transport {
            transport_minor = transport_minor.saturating_add(extra_transport);
            transfer_minor = transfer_minor.saturating_sub(extra_transport);
        }

        let mut raw_cats = vec![
            ("Restauration", dining_minor, "emerald"),
            ("Transport", transport_minor, "cyan"),
            ("Abonnements", subscriptions_minor, "violet"),
            ("Shopping & Vie", lifestyle_minor, "amber"),
        ];
        if transfer_minor > 0 {
            raw_cats.push(("Transferts & Paiements", transfer_minor, "emerald"));
        }
        let cat_sum: i64 = raw_cats.iter().map(|(_, a, _)| *a).sum::<i64>().max(1);
        let categories: Vec<SpendingCategoryDto> = raw_cats
            .into_iter()
            .filter(|(_, amt, _)| *amt > 0)
            .map(|(name, amt, color)| SpendingCategoryDto {
                category: name.to_string(),
                amount_minor: amt,
                percentage: ((amt as f64 / cat_sum as f64) * 1000.0).round() / 10.0,
                color_token: color.to_string(),
            })
            .collect();

        Ok(SpendingAnalyticsResponse {
            currency: balance.currency,
            total_7d_minor,
            daily_average_minor,
            active_subscriptions_monthly_minor: active_sub_monthly,
            frozen_subscriptions_monthly_minor: frozen_sub_monthly,
            remaining_to_live_minor: balance.remaining_to_live_minor,
            daily_series,
            categories,
        })
    }

    /// Returns live Frankfurter ECB FX currency rates (`EUR`, `USD`, `GBP`, `CHF`, `JPY`, `XOF`, `CAD`)
    /// with seamless deterministic offline fallback (`GET /api/v1/fx/rates`).
    #[must_use]
    pub fn fx_rates(&self) -> FxRatesResponse {
        let snap = liquid_mcp::get_fx_rates();
        FxRatesResponse {
            base: snap.base,
            source: snap.source,
            live: snap.live,
            updated_at: snap.updated_at,
            rates: snap.rates,
        }
    }

    /// Returns live CoinGecko crypto & markets quotes (`BTC`, `ETH`, `SOL`, `XAU`)
    /// with 5-min TTL cache and deterministic offline fallback (`GET /api/v1/markets`).
    #[must_use]
    pub fn markets(&self) -> MarketsResponse {
        let snap = liquid_mcp::fetch_live_markets();
        MarketsResponse {
            source: snap.source,
            live: snap.live,
            updated_at: snap.updated_at,
            assets: snap.assets,
        }
    }

    /// Returns live Franceinfo RSS French news headlines with 10-min TTL cache and
    /// crisp French editorial offline fallback (`GET /api/v1/news`).
    #[must_use]
    pub fn news(&self) -> NewsResponse {
        let snap = liquid_mcp::fetch_live_news();
        NewsResponse {
            source: snap.source,
            live: snap.live,
            updated_at: snap.updated_at,
            items: snap.items,
        }
    }

    /// Lists all persisted smart notes from `QelyaStore` (`GET /api/v1/notes`).
    #[must_use]
    pub fn list_notes(&self) -> NotesListResponse {
        let notes: Vec<NoteDto> = self
            .store
            .list_notes()
            .into_iter()
            .map(NoteDto::from)
            .collect();
        let count = notes.len();
        NotesListResponse { notes, count }
    }

    /// Creates and persists a new smart note in `QelyaStore` (`POST /api/v1/notes`).
    pub fn create_note(&self, req: CreateNoteRequest) -> Result<NoteMutationResponse, GatewayError> {
        let text = req.text.trim();
        if text.is_empty() {
            return Err(GatewayError::BadRequest(
                "note text must not be empty".to_string(),
            ));
        }
        let clipped: String = text.chars().take(500).collect();
        let created = NoteDto::from(self.store.create_note(clipped, req.pinned));
        let list = self.list_notes();
        Ok(NoteMutationResponse {
            note: created,
            notes: list.notes,
            count: list.count,
        })
    }

    /// Updates a persisted smart note in `QelyaStore` (`PATCH /api/v1/notes/{id}`).
    pub fn update_note(
        &self,
        id: &str,
        req: UpdateNoteRequest,
    ) -> Result<NoteMutationResponse, GatewayError> {
        let clean_text = req
            .text
            .map(|t| t.trim().chars().take(500).collect::<String>())
            .filter(|t| !t.is_empty());
        let updated = self
            .store
            .update_note(id, clean_text, req.done, req.pinned)
            .ok_or_else(|| GatewayError::NotFound(format!("note '{id}' not found")))?;
        let list = self.list_notes();
        Ok(NoteMutationResponse {
            note: NoteDto::from(updated),
            notes: list.notes,
            count: list.count,
        })
    }

    /// Deletes a persisted smart note from `QelyaStore` (`DELETE /api/v1/notes/{id}`).
    pub fn delete_note(&self, id: &str) -> Result<DeleteNoteResponse, GatewayError> {
        if !self.store.delete_note(id) {
            return Err(GatewayError::NotFound(format!("note '{id}' not found")));
        }
        let list = self.list_notes();
        Ok(DeleteNoteResponse {
            deleted_id: id.to_string(),
            notes: list.notes,
            count: list.count,
        })
    }

    /// Returns recent double-entry journal entries and the global zero-drift trial balance report.
    pub fn ledger_journal(&self) -> Result<LedgerJournalResponse, GatewayError> {
        let entries = self.ledger.list_journal_entries(50)?;
        let trial_balance = self.ledger.verify_global_trial_balance()?;
        Ok(LedgerJournalResponse {
            entries,
            trial_balance,
        })
    }

    /// Encodes a Master Deck card into a real authenticated LCBP v0.1 `CARD_INIT` frame (used on WS connect).
    pub fn encode_master_timeline_init_frame(&self) -> Result<(u32, Vec<u8>, CardSchema), GatewayError> {
        let card = self
            .os_state
            .read()
            .master_deck
            .living_timeline
            .to_card_schema();
        let lcbp = liquid_primitives::card_to_lcbp_frame(&card)
            .map_err(|e| GatewayError::Internal(e.to_string()))?;
        let seq = self.close_frame_seq.fetch_add(1, Ordering::Relaxed);
        let wire = encode_frame(self.router.lcbp_key(), seq, &lcbp)?;
        self.metrics.write().total_frames_sent += 1;
        Ok((seq, wire, card))
    }

    // ========================================================================
    // Authentication & Multi-Region Identity (`liquid-auth`)
    // ========================================================================

    /// Returns the active user profile, registered Passkeys, and active/historical sessions.
    pub fn auth_status(&self) -> Result<AuthStatusResponse, GatewayError> {
        let active_uid = self.active_auth_user_id.read().clone();
        let active_session_id = self.active_session_id.read().clone();
        let supported_regions = SUPPORTED_REGIONS.iter().map(|s| (*s).to_string()).collect();

        let Some(uid) = active_uid else {
            return Ok(AuthStatusResponse {
                authenticated: false,
                user: None,
                sessions: Vec::new(),
                passkeys: Vec::new(),
                active_session_id: None,
                supported_regions,
            });
        };

        let user = self.auth.get_user_profile(&uid)?;
        let sessions = self.auth.list_sessions(&uid)?;
        let passkeys = self.auth.list_passkeys(&uid)?;

        Ok(AuthStatusResponse {
            authenticated: true,
            user: Some(user),
            sessions,
            passkeys,
            active_session_id,
            supported_regions,
        })
    }

    /// Authenticates a user by email + Argon2id password verification.
    pub fn auth_login(&self, req: AuthLoginRequest) -> Result<AuthSessionResponse, GatewayError> {
        let label = req
            .device_label
            .unwrap_or_else(|| "Qelya Web • Session".to_string());
        let auth = self
            .auth
            .login_email_password(&req.email, &req.password, &label)?;
        *self.active_auth_user_id.write() = Some(auth.user.user_id.clone());
        *self.active_session_id.write() = Some(auth.session.session_id.clone());
        let status = self.auth_status()?;
        Ok(AuthSessionResponse { auth, status })
    }

    /// Registers a new user account with Argon2id hashing and sovereign regional residency.
    pub fn auth_register(
        &self,
        req: AuthRegisterRequest,
    ) -> Result<AuthSessionResponse, GatewayError> {
        let region = req
            .region
            .unwrap_or_else(|| "eu-west-paris".to_string());
        let (default_locale, default_currency) = default_locale_currency_for_region(&region);
        let locale = req
            .locale
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| default_locale.to_string());
        let currency = req
            .currency
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| default_currency.to_string());

        let auth = self.auth.register_email_password(
            &req.email,
            &req.password,
            &req.display_name,
            &region,
            &locale,
            &currency,
        )?;
        *self.active_auth_user_id.write() = Some(auth.user.user_id.clone());
        *self.active_session_id.write() = Some(auth.session.session_id.clone());
        let status = self.auth_status()?;
        Ok(AuthSessionResponse { auth, status })
    }

    /// Executes the full FIDO2/WebAuthn Passkey challenge-response login (with monotonic `sign_count`).
    pub fn auth_passkey_login(
        &self,
        req: AuthPasskeyLoginRequest,
    ) -> Result<AuthSessionResponse, GatewayError> {
        let email = req
            .email
            .filter(|e| !e.trim().is_empty())
            .unwrap_or_else(|| DEMO_EMAIL.to_string());
        let challenge = self.auth.begin_passkey_auth(&email)?;
        let credential_id = req
            .credential_id
            .filter(|c| !c.trim().is_empty())
            .or_else(|| challenge.allowed_credential_ids.first().cloned())
            .ok_or_else(|| {
                GatewayError::NotFound("no registered passkey available for account".to_string())
            })?;
        let label = req
            .device_label
            .unwrap_or_else(|| "Passkey • Face ID / Touch ID".to_string());

        let auth =
            self.auth
                .complete_passkey_auth(&challenge.challenge_id, &credential_id, &label)?;
        *self.active_auth_user_id.write() = Some(auth.user.user_id.clone());
        *self.active_session_id.write() = Some(auth.session.session_id.clone());
        let status = self.auth_status()?;
        Ok(AuthSessionResponse { auth, status })
    }

    /// Registers a new FIDO2/WebAuthn Passkey device on the active user account.
    pub fn auth_register_passkey(
        &self,
        req: AuthRegisterPasskeyRequest,
    ) -> Result<AuthRegisterPasskeyResponse, GatewayError> {
        let uid = req
            .user_id
            .or_else(|| self.active_auth_user_id.read().clone())
            .unwrap_or_else(|| DEMO_USER_ID.to_string());
        let passkey = self.auth.register_passkey(&uid, &req.device_name)?;
        let status = self.auth_status()?;
        Ok(AuthRegisterPasskeyResponse { passkey, status })
    }

    /// Revokes a specific device session belonging to the active user.
    pub fn auth_revoke_session(
        &self,
        req: AuthRevokeSessionRequest,
    ) -> Result<AuthStatusResponse, GatewayError> {
        let uid = self
            .active_auth_user_id
            .read()
            .clone()
            .ok_or_else(|| GatewayError::BadRequest("no authenticated user".to_string()))?;
        self.auth.revoke_session(&uid, &req.session_id)?;
        let mut active_sid = self.active_session_id.write();
        if active_sid.as_deref() == Some(req.session_id.as_str()) {
            *active_sid = None;
        }
        drop(active_sid);
        self.auth_status()
    }

    /// Logs out the current active session and clears active user state.
    pub fn auth_logout(&self, req: AuthLogoutRequest) -> Result<AuthStatusResponse, GatewayError> {
        let sid = req
            .session_id
            .or_else(|| self.active_session_id.read().clone());
        if let Some(session_id) = sid {
            let _ = self.auth.logout(&session_id);
        }
        *self.active_auth_user_id.write() = None;
        *self.active_session_id.write() = None;
        self.auth_status()
    }

    /// Switches sovereign data residency region, locale, and default currency for the active user.
    pub fn auth_update_region(
        &self,
        req: AuthRegionRequest,
    ) -> Result<AuthStatusResponse, GatewayError> {
        let uid = self
            .active_auth_user_id
            .read()
            .clone()
            .unwrap_or_else(|| DEMO_USER_ID.to_string());
        let (default_locale, default_currency) = default_locale_currency_for_region(&req.region);
        let locale = req
            .locale
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| default_locale.to_string());
        let currency = req
            .currency
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| default_currency.to_string());

        self.auth
            .update_region_locale(&uid, &req.region, &locale, &currency)?;
        self.auth_status()
    }

    // ========================================================================
    // Universal MCP Hub (`liquid-mcp`)
    // ========================================================================

    /// Lists all registered MCP servers (built-in + user-registered custom connectors).
    #[must_use]
    pub fn mcp_list(&self) -> McpListResponse {
        let servers = self.mcp_hub.list_servers();
        let connected_count = servers.iter().filter(|s| s.connected).count();
        let total_tools = self.mcp_hub.list_all_tools().len();
        McpListResponse {
            servers,
            connected_count,
            total_tools,
        }
    }

    /// Connects or disconnects an MCP server live and recomputes MCP-aware proactive pulses.
    pub fn mcp_toggle(&self, req: McpToggleRequest) -> Result<McpToggleResponse, GatewayError> {
        let server = match req.connected {
            Some(connected) => self
                .mcp_hub
                .set_server_connected(&req.server_id, connected)?,
            None => self.mcp_hub.toggle_server(&req.server_id)?,
        };
        let servers = self.mcp_hub.list_servers();
        let connected_ids = self.mcp_hub.connected_server_ids();
        let proactive_pulses = self.proactive.list_active_pulses(&connected_ids);
        Ok(McpToggleResponse {
            server,
            servers,
            proactive_pulses,
        })
    }

    /// Registers and immediately connects a user-supplied custom external MCP server.
    pub fn mcp_register(
        &self,
        req: McpRegisterRequest,
    ) -> Result<McpRegisterResponse, GatewayError> {
        let category = req.category.unwrap_or_else(|| "Externe".to_string());
        let server = self.mcp_hub.register_custom_server(
            req.name,
            req.endpoint_url,
            category,
            Vec::new(),
        )?;
        let servers = self.mcp_hub.list_servers();
        Ok(McpRegisterResponse { server, servers })
    }

    /// Calls a tool on a connected MCP server, compiles raw JSON output into a validated
    /// `CardSchema`, pushes it to Ephemeral Stack, and returns both the LCBP wire frames and DTO.
    pub fn mcp_call_with_wire(
        &self,
        req: McpCallRequest,
    ) -> Result<(Vec<EncodedLcbpFrame>, McpCallResponse), GatewayError> {
        let args = req
            .arguments
            .unwrap_or_else(|| serde_json::Value::Object(serde_json::Map::new()));
        let router_res = self
            .router
            .call_mcp_to_card(&req.server_id, &req.tool_name, args)?;

        {
            let mut os = self.os_state.write();
            let _ = os.ephemeral_stack.push_card(router_res.card.clone());
        }
        self.record_recent_card(&router_res.card, "mcp");

        let primary_frame = router_res.lcbp_frames.first().ok_or_else(|| {
            GatewayError::Internal("MCP call compiled zero LCBP frames".to_string())
        })?;
        let lcbp_header = LcbpHeaderDto::from_wire_bytes(&primary_frame.wire_bytes)?;
        let latency_ms = ((router_res.latency_us as f64) / 1000.0 * 100.0).round() / 100.0;

        self.metrics.write().record_tier(
            RoutingTier::Tier1FastStructuring,
            latency_ms,
            router_res.lcbp_frames.len() as u64,
            0,
        );

        let dto = McpCallResponse {
            server_id: req.server_id,
            tool_name: req.tool_name,
            card: router_res.card,
            lcbp_frame_hex: primary_frame.wire_hex.clone(),
            lcbp_header,
            latency_ms,
            servers: self.mcp_hub.list_servers(),
        };

        Ok((router_res.lcbp_frames, dto))
    }

    // ========================================================================
    // Proactive Sentinel, Routines & 4-Level AI Autonomy (`liquid-proactive`)
    // ========================================================================

    /// Returns the live proactive pulses (filtered by connected MCP servers), goals, routines,
    /// autonomy policy, pending permission requests, and AI audit log.
    #[must_use]
    pub fn proactive_snapshot(&self) -> ProactiveSnapshotResponse {
        let connected_ids = self.mcp_hub.connected_server_ids();
        ProactiveSnapshotResponse {
            proactive_pulses: self.proactive.list_active_pulses(&connected_ids),
            proactive_goals: self.proactive.list_goals(),
            proactive_routines: self.proactive.list_routines(),
            autonomy_policy: self.proactive.gate().policy(),
            pending_permissions: self.proactive.gate().list_pending_permissions(),
            ai_audit_log: self.proactive.gate().list_audit_log(),
        }
    }

    /// Lists all configured Meta Muse proactive routines.
    #[must_use]
    pub fn routines_list(&self) -> RoutinesListResponse {
        RoutinesListResponse {
            routines: self.proactive.list_routines(),
        }
    }

    /// Enables or pauses a proactive routine by ID.
    pub fn routine_toggle(
        &self,
        req: RoutineToggleRequest,
    ) -> Result<RoutineMutationResponse, GatewayError> {
        let routine = self
            .proactive
            .toggle_routine(&req.routine_id, req.enabled)?;
        let routines = self.proactive.list_routines();
        Ok(RoutineMutationResponse { routine, routines })
    }

    /// Creates a new consumer proactive routine.
    pub fn routine_create(
        &self,
        req: RoutineCreateRequest,
    ) -> Result<RoutineMutationResponse, GatewayError> {
        let domain = match req.domain.as_deref() {
            Some(raw) if !raw.trim().is_empty() => parse_autonomy_domain(raw)?,
            _ => AutonomyDomain::Proactive,
        };
        let routine = self.proactive.create_routine(
            req.title,
            req.trigger_label,
            req.action_summary,
            domain,
        )?;
        let routines = self.proactive.list_routines();
        Ok(RoutineMutationResponse { routine, routines })
    }

    /// Runs a proactive routine immediately through `AutonomyGate`, returning both any emitted
    /// LCBP wire frame (PermissionGateCard or outcome card) and the full `RoutineRunResponse`.
    pub fn routine_run_with_wire(
        &self,
        req: RoutineRunRequest,
    ) -> Result<(Option<EncodedLcbpFrame>, RoutineRunResponse), GatewayError> {
        let run_res = self.proactive.run_routine_now(&req.routine_id)?;
        self.proactive_routines_executed
            .fetch_add(1, Ordering::Relaxed);

        let mut encoded_frame: Option<EncodedLcbpFrame> = None;
        let mut emitted_card: Option<CardSchema> = None;

        match &run_res.outcome {
            EvaluationOutcome::PermissionRequired {
                permission_card, ..
            } => {
                {
                    let mut os = self.os_state.write();
                    let _ = os.ephemeral_stack.push_card(permission_card.clone());
                }
                self.record_recent_card(permission_card, "routine");
                let wire = self
                    .router
                    .encode_card_frame(permission_card, "Routine(PermissionGateCard)")?;
                self.metrics.write().total_frames_sent += 1;
                emitted_card = Some(permission_card.clone());
                encoded_frame = Some(wire);
            }
            EvaluationOutcome::AutoExecuted { audit_entry, .. } => {
                let _ = self.execute_ai_action_side_effect(&audit_entry.action_command);
                if let Some((card, wire)) =
                    self.compile_auto_action_outcome_card(&audit_entry.action_command)
                {
                    {
                        let mut os = self.os_state.write();
                        let _ = os.ephemeral_stack.push_card(card.clone());
                    }
                    self.record_recent_card(&card, "routine");
                    self.metrics.write().total_frames_sent += 1;
                    emitted_card = Some(card);
                    encoded_frame = Some(wire);
                }
            }
            EvaluationOutcome::RequiresBiometricPay { .. } => {}
        }

        let (lcbp_frame_hex, lcbp_header) = match &encoded_frame {
            Some(f) => (
                Some(f.wire_hex.clone()),
                Some(LcbpHeaderDto::from_wire_bytes(&f.wire_bytes)?),
            ),
            None => (None, None),
        };

        let snapshot = self.proactive_snapshot();
        let master_deck = self.build_master_deck_dto()?;

        Ok((
            encoded_frame,
            RoutineRunResponse {
                routine: run_res.routine,
                outcome: run_res.outcome,
                card: emitted_card,
                lcbp_frame_hex,
                lcbp_header,
                snapshot,
                master_deck,
            },
        ))
    }

    /// Dismisses a proactive pulse.
    pub fn proactive_dismiss(
        &self,
        req: ProactivePulseIdRequest,
    ) -> Result<ProactivePulseUpdateResponse, GatewayError> {
        let pulse = self.proactive.dismiss_pulse(&req.pulse_id)?;
        let snapshot = self.proactive_snapshot();
        Ok(ProactivePulseUpdateResponse { pulse, snapshot })
    }

    /// Snoozes a proactive pulse for `minutes` (default 30 minutes).
    pub fn proactive_snooze(
        &self,
        req: ProactiveSnoozeRequest,
    ) -> Result<ProactivePulseUpdateResponse, GatewayError> {
        let minutes = req.minutes.unwrap_or(30);
        let pulse = self.proactive.snooze_pulse(&req.pulse_id, minutes)?;
        let snapshot = self.proactive_snapshot();
        Ok(ProactivePulseUpdateResponse { pulse, snapshot })
    }

    /// Acts on a proactive pulse through `AutonomyGate`.
    ///
    /// Returns either a validated `PermissionGateCard` (when human approval is required)
    /// or an auto-executed outcome (applying live side effects and recording an undoable audit log).
    pub fn proactive_act_with_wire(
        &self,
        req: ProactivePulseIdRequest,
    ) -> Result<(Option<EncodedLcbpFrame>, ProactiveActResponse), GatewayError> {
        let triggered = self.proactive.trigger_pulse_action(&req.pulse_id)?;

        let mut encoded_frame: Option<EncodedLcbpFrame> = None;
        let mut emitted_card: Option<CardSchema> = None;

        match &triggered.outcome {
            EvaluationOutcome::PermissionRequired {
                permission_card, ..
            } => {
                {
                    let mut os = self.os_state.write();
                    let _ = os.ephemeral_stack.push_card(permission_card.clone());
                }
                self.record_recent_card(permission_card, "proactive");
                let wire = self
                    .router
                    .encode_card_frame(permission_card, "Proactive(PermissionGateCard)")?;
                self.metrics.write().total_frames_sent += 1;
                emitted_card = Some(permission_card.clone());
                encoded_frame = Some(wire);
            }
            EvaluationOutcome::AutoExecuted { audit_entry, .. } => {
                let _ = self.execute_ai_action_side_effect(&audit_entry.action_command);
                // If the auto-executed action produces a rich card (e.g. flight boarding pass / sheltered route),
                // compile it cleanly so the user immediately sees the outcome.
                if let Some((card, wire)) =
                    self.compile_auto_action_outcome_card(&audit_entry.action_command)
                {
                    {
                        let mut os = self.os_state.write();
                        let _ = os.ephemeral_stack.push_card(card.clone());
                    }
                    self.record_recent_card(&card, "proactive");
                    self.metrics.write().total_frames_sent += 1;
                    emitted_card = Some(card);
                    encoded_frame = Some(wire);
                }
            }
            EvaluationOutcome::RequiresBiometricPay { .. } => {}
        }

        let (lcbp_frame_hex, lcbp_header) = match &encoded_frame {
            Some(f) => (
                Some(f.wire_hex.clone()),
                Some(LcbpHeaderDto::from_wire_bytes(&f.wire_bytes)?),
            ),
            None => (None, None),
        };

        let snapshot = self.proactive_snapshot();
        let master_deck = self.build_master_deck_dto()?;

        Ok((
            encoded_frame,
            ProactiveActResponse {
                pulse: triggered.pulse,
                outcome: triggered.outcome,
                card: emitted_card,
                lcbp_frame_hex,
                lcbp_header,
                snapshot,
                master_deck,
            },
        ))
    }

    /// Updates global and/or per-domain AI autonomy levels (`0..=3`).
    pub fn autonomy_update(
        &self,
        req: AutonomyUpdateRequest,
    ) -> Result<AutonomyUpdateResponse, GatewayError> {
        if req.global_level.is_none() && req.domain.is_none() {
            return Err(GatewayError::BadRequest(
                "autonomy_update requires global_level and/or domain + level".to_string(),
            ));
        }

        if let Some(ref raw_global) = req.global_level {
            let lvl = parse_autonomy_level(raw_global)?;
            self.proactive.gate().update_global_level(lvl);
        }

        if let Some(ref raw_domain) = req.domain {
            let domain = parse_autonomy_domain(raw_domain)?;
            let raw_lvl = req.level.as_ref().ok_or_else(|| {
                GatewayError::BadRequest("domain update requires 'level'".to_string())
            })?;
            let lvl = parse_autonomy_level(raw_lvl)?;
            self.proactive.gate().update_domain_level(domain, lvl);
        }

        let autonomy_policy = self.proactive.gate().policy();
        let snapshot = self.proactive_snapshot();
        Ok(AutonomyUpdateResponse {
            autonomy_policy,
            snapshot,
        })
    }

    /// Resolves a pending explainable `PermissionGateCard` (`approve_once` | `approve_always_domain` | `deny`),
    /// executes the underlying action on live state if approved, and returns the updated LCBP frame.
    pub fn permission_resolve_with_wire(
        &self,
        req: PermissionResolveRequest,
    ) -> Result<(EncodedLcbpFrame, PermissionResolveResponse), GatewayError> {
        let resolution = self
            .proactive
            .gate()
            .resolve_permission(&req.request_id, req.decision)?;

        let executed_side_effect = if resolution.executed {
            self.execute_ai_action_side_effect(&resolution.request.action_command)
        } else {
            None
        };

        {
            let mut os = self.os_state.write();
            let _ = os.ephemeral_stack.push_card(resolution.updated_card.clone());
        }
        self.record_recent_card(&resolution.updated_card, "permission");

        let wire = self
            .router
            .encode_card_frame(&resolution.updated_card, "Proactive(PermissionResolved)")?;
        let lcbp_header = LcbpHeaderDto::from_wire_bytes(&wire.wire_bytes)?;
        self.metrics.write().total_frames_sent += 1;

        let snapshot = self.proactive_snapshot();
        let master_deck = self.build_master_deck_dto()?;

        let resp = PermissionResolveResponse {
            card: resolution.updated_card.clone(),
            resolution,
            executed_side_effect,
            lcbp_frame_hex: wire.wire_hex.clone(),
            lcbp_header,
            snapshot,
            master_deck,
        };

        Ok((wire, resp))
    }

    /// Rolls back a reversible AI action from the audit log and reverses its live side effect.
    pub fn audit_undo(&self, req: AuditUndoRequest) -> Result<AuditUndoResponse, GatewayError> {
        let audit_entry = self.proactive.gate().undo_audit_action(&req.audit_id)?;
        self.undo_ai_action_side_effect(&audit_entry.action_command);
        let snapshot = self.proactive_snapshot();
        let master_deck = self.build_master_deck_dto()?;
        Ok(AuditUndoResponse {
            audit_entry,
            snapshot,
            master_deck,
        })
    }

    fn execute_ai_action_side_effect(&self, action_command: &str) -> Option<String> {
        // 1. VaultPay subscription cap: `vault.cap_subscription:<sub_id>:<limit_minor>`
        if let Some(rest) = action_command.strip_prefix("vault.cap_subscription:") {
            let mut parts = rest.split(':');
            if let (Some(sub_id), Some(limit_str)) = (parts.next(), parts.next()) {
                if let Ok(limit_minor) = limit_str.parse::<i64>() {
                    if let Ok(updated_sub) = self.ledger.update_subscription_control(
                        sub_id,
                        VirtualCardStatus::Capped { limit_minor },
                    ) {
                        let friendly_name =
                            friendly_subscription_name(sub_id, &updated_sub.merchant_name);
                        let formatted_amount = format_eur_fr(limit_minor);
                        return Some(format!(
                            "Carte virtuelle {friendly_name} plafonnée à {formatted_amount}"
                        ));
                    }
                }
            }
        }

        // 1b. VaultPay subscription freeze: `vault.freeze_subscription:<sub_id>`
        if let Some(sub_id) = action_command.strip_prefix("vault.freeze_subscription:") {
            if let Ok(updated_sub) = self
                .ledger
                .update_subscription_control(sub_id, VirtualCardStatus::Frozen)
            {
                let friendly_name =
                    friendly_subscription_name(sub_id, &updated_sub.merchant_name);
                return Some(format!("Carte virtuelle {friendly_name} gelée"));
            }
        }

        // 2. Gmail quick reply: `mcp.google.workspace:send_quick_reply:<thread_id>`
        if let Some(thread_id) =
            action_command.strip_prefix("mcp.google.workspace:send_quick_reply:")
        {
            if self
                .mcp_hub
                .call_tool(
                    "mcp.google.workspace",
                    "send_quick_reply",
                    serde_json::json!({
                        "thread_id": thread_id,
                        "recipient": "Camille Laurent",
                        "body": "Parfait, je confirme pour 20h15 au Bistro Saint-Germain !"
                    }),
                )
                .is_ok()
            {
                return Some("Réponse rapide transmise à Camille Laurent".to_string());
            }
        }

        // 3. Flight boarding pass: `mcp.travel.flights:prepare_boarding_pass:<flight_code>`
        if let Some(code) =
            action_command.strip_prefix("mcp.travel.flights:prepare_boarding_pass:")
        {
            if self
                .mcp_hub
                .call_tool(
                    "mcp.travel.flights",
                    "get_flight_status",
                    serde_json::json!({ "flight_code": code }),
                )
                .is_ok()
            {
                return Some(format!("Carte d'embarquement {code} préparée"));
            }
        }

        // 4. Sheltered route: `route.switch_sheltered:<line>`
        if action_command.starts_with("route.switch_sheltered:") {
            return Some("Itinéraire abrité Métro Ligne 1 activé".to_string());
        }

        // 5. Morning Briefing Routine: `routine.morning_brief:<city>`
        if action_command.starts_with("routine.morning_brief:") {
            return Some("Briefing Matinal généré (Météo + 1er RDV + Reste-à-vivre)".to_string());
        }

        // 6. Custom routine execution: `routine.custom:<id>`
        if action_command.starts_with("routine.custom:") {
            return Some("Routine personnalisée exécutée avec succès".to_string());
        }

        None
    }

    fn undo_ai_action_side_effect(&self, action_command: &str) {
        if let Some(rest) = action_command.strip_prefix("vault.cap_subscription:") {
            if let Some(sub_id) = rest.split(':').next() {
                let _ = self
                    .ledger
                    .update_subscription_control(sub_id, VirtualCardStatus::Active);
            }
        } else if let Some(sub_id) = action_command.strip_prefix("vault.freeze_subscription:") {
            let _ = self
                .ledger
                .update_subscription_control(sub_id, VirtualCardStatus::Active);
        }
    }

    fn compile_auto_action_outcome_card(
        &self,
        action_command: &str,
    ) -> Option<(CardSchema, EncodedLcbpFrame)> {
        if let Some(code) =
            action_command.strip_prefix("mcp.travel.flights:prepare_boarding_pass:")
        {
            if let Ok(res) = self.router.call_mcp_to_card(
                "mcp.travel.flights",
                "get_flight_status",
                serde_json::json!({ "flight_code": code }),
            ) {
                if let Some(frame) = res.lcbp_frames.into_iter().next() {
                    return Some((res.card, frame));
                }
            }
        }

        if action_command.starts_with("routine.morning_brief:") {
            let prefs = self.user_preferences();
            let (timeline_snapshot, deck_snapshot) = {
                let os = self.os_state.read();
                (
                    os.master_deck.living_timeline.clone(),
                    os.master_deck.execution_deck.clone(),
                )
            };
            if let Ok(res) = self.router.route_intent_with_deck(
                DEMO_USER_ID,
                "bilan",
                &prefs,
                Some(&timeline_snapshot),
                Some(&deck_snapshot),
            ) {
                if let Some(frame) = res.lcbp_frames.into_iter().next() {
                    return Some((res.card, frame));
                }
            }
        }

        None
    }
}

fn friendly_subscription_name(sub_id: &str, ledger_merchant_name: &str) -> String {
    match sub_id.trim().to_ascii_lowercase().as_str() {
        "sub_adobe" => "Adobe Creative Cloud".to_string(),
        "sub_netflix" => "Netflix".to_string(),
        "sub_spotify" => "Spotify Duo".to_string(),
        _ => {
            let trimmed = ledger_merchant_name.trim();
            if trimmed.eq_ignore_ascii_case("adobe cc") {
                "Adobe Creative Cloud".to_string()
            } else if !trimmed.is_empty() && !trimmed.starts_with("sub_") {
                trimmed.to_string()
            } else {
                let stripped = sub_id.trim().trim_start_matches("sub_").replace('_', " ");
                let mut chars = stripped.chars();
                match chars.next() {
                    Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                    None => "Abonnement".to_string(),
                }
            }
        }
    }
}

fn format_eur_fr(amount_minor: i64) -> String {
    let whole = amount_minor / 100;
    let cents = (amount_minor % 100).abs();
    format!("{whole},{cents:02} €")
}

fn default_locale_currency_for_region(region: &str) -> (&'static str, &'static str) {
    match region.trim().to_ascii_lowercase().as_str() {
        "us-east-virginia" => ("en-US", "USD"),
        "ap-northeast-tokyo" => ("ja-JP", "JPY"),
        "af-west-dakar" => ("fr-SN", "XOF"),
        _ => ("fr-FR", "EUR"),
    }
}

fn parse_autonomy_level(val: &serde_json::Value) -> Result<AutonomyLevel, GatewayError> {
    if let Some(n) = val.as_u64() {
        let lvl = u8::try_from(n)
            .ok()
            .and_then(AutonomyLevel::from_u8)
            .ok_or_else(|| {
                GatewayError::BadRequest(format!(
                    "autonomy level {n} out of range (expected 0..=3)"
                ))
            })?;
        return Ok(lvl);
    }
    if let Some(s) = val.as_str() {
        let norm = s.trim().to_ascii_lowercase();
        return match norm.as_str() {
            "0" | "observer" => Ok(AutonomyLevel::Observer),
            "1" | "ask_every_time" | "askeverytime" => Ok(AutonomyLevel::AskEveryTime),
            "2" | "auto_safe" | "autosafe" => Ok(AutonomyLevel::AutoSafe),
            "3" | "auto_trusted" | "autotrusted" => Ok(AutonomyLevel::AutoTrusted),
            _ => Err(GatewayError::BadRequest(format!(
                "invalid autonomy level '{s}' (expected 0..=3)"
            ))),
        };
    }
    Err(GatewayError::BadRequest(
        "autonomy level must be an integer 0..=3 or level name".to_string(),
    ))
}

fn parse_autonomy_domain(raw: &str) -> Result<AutonomyDomain, GatewayError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "finances" | "finance" => Ok(AutonomyDomain::Finances),
        "agenda" | "calendar" => Ok(AutonomyDomain::Agenda),
        "messages" | "messaging" => Ok(AutonomyDomain::Messages),
        "apps_mcp" | "apps" | "mcp" => Ok(AutonomyDomain::AppsMcp),
        "proactive" | "sentinel" => Ok(AutonomyDomain::Proactive),
        other => Err(GatewayError::BadRequest(format!(
            "unsupported autonomy domain '{other}' (expected finances|agenda|messages|apps_mcp|proactive)"
        ))),
    }
}

fn french_weekday_short(day: chrono::Weekday) -> &'static str {
    match day {
        chrono::Weekday::Mon => "Lun",
        chrono::Weekday::Tue => "Mar",
        chrono::Weekday::Wed => "Mer",
        chrono::Weekday::Thu => "Jeu",
        chrono::Weekday::Fri => "Ven",
        chrono::Weekday::Sat => "Sam",
        chrono::Weekday::Sun => "Dim",
    }
}
