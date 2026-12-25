//! 3-Tier Hybrid AI Router orchestrating Tier 0 (On-Device Reflex),
//! Tier 1 (Wasmtime LSM + Double-Entry Ledger Fast UI Structuring),
//! Tier 2 (L'Œil Vision Multimodal Pipeline), and optional Tier 3 Cloud LLM.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use lcbp_protocol::{FrameType, LcbpFrame};
use liquid_core::{
    classify_offline_intent_with_deck, extract_numeric_tokens, extract_time_hhmm,
    format_minor_currency, mutate_card_voice, normalize_telegraphic, ExecutionDeckState,
    LivingTimelineState, UserPreferences,
};
use liquid_ledger::{IssuedTxChallenge, LedgerStore, PaymentRailKind};
use liquid_mcp::{
    McpError, McpHub, McpUiCompiler, SERVER_DEV_GITHUB, SERVER_GOOGLE_WORKSPACE,
    SERVER_KNOWLEDGE_WIKI, SERVER_MEDIA_SPOTIFY, SERVER_TRAVEL_FLIGHTS, SERVER_WEATHER_GLOBAL,
};
use liquid_primitives::{
    card_to_lcbp_frame, patch_to_lcbp_frame, ActionChip, ActionChipRow, AlertBanner, CardLayer,
    CardPatch, CardSchema, CardValidator, GeoPoint, HeaderStat, MapMarker, OptionSelector,
    PriceComparator, PriceHistoryPoint, PrimitiveNode, SelectableOption, SemanticTone,
    SpatialMiniMap, TimeSlot, TimeSlotPicker, TimelineStream,
};
use liquid_proactive::ProactiveSentinel;
use liquid_wasm_sandbox::{
    LsmRegistry, PluginExecutionResult, SERVICE_BISTRO_PARIS, SERVICE_RETAIL_ORACLE,
    SERVICE_TRANSIT_PARIS,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::RouterError;
use crate::provider::{ExternalLlmProvider, ExternalLlmRequest};
use crate::vision::{
    encode_wire_frame, run_vision_pipeline, verified_pay_from_challenge, EncodedLcbpFrame,
    VisionSceneKind, VisionStreamResult,
};

/// Processing tier selected by [`AiRouter`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoutingTier {
    /// On-device deterministic reflex (< 20 ms, 100% offline capable).
    Tier0Reflex,
    /// Fast UI structuring with Wasmtime LSM sandboxes & real Ledger `TX_CHALLENGE` (< 250 ms).
    Tier1FastStructuring,
    /// Multimodal vision progressive LCBP streaming (L'Œil).
    Tier2VisionMultimodal,
    /// Optional pluggable cloud LLM fallback (validated strictly against `CardValidator`).
    Tier3ExternalLlm,
}

/// Complete output of a routed user intent, including validated [`CardSchema`] and real LCBP wire frames.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RouterResult {
    pub tier: RoutingTier,
    pub card: CardSchema,
    pub lcbp_frames: Vec<EncodedLcbpFrame>,
    pub issued_challenge: Option<IssuedTxChallenge>,
    pub wasm_executions: Vec<PluginExecutionResult>,
    pub latency_us: u64,
    pub matched_service_id: Option<String>,
    pub summary: String,
}

/// Orchestrator implementing the 3-Tier Hybrid AI Pipeline + MCP Hub + Proactive Sentinel for Liquid Cards OS.
pub struct AiRouter {
    ledger: Arc<dyn LedgerStore>,
    registry: Arc<LsmRegistry>,
    mcp_hub: Arc<McpHub>,
    proactive: Arc<ProactiveSentinel>,
    lcbp_key: [u8; 32],
    next_card_id: AtomicU64,
    next_frame_seq: AtomicU32,
    external_provider: Option<Arc<dyn ExternalLlmProvider>>,
}

impl AiRouter {
    /// Creates an [`AiRouter`] backed by the provided [`LedgerStore`], [`LsmRegistry`], and 32-byte LCBP AEAD key.
    /// Automatically initializes a default [`McpHub`] and [`ProactiveSentinel`].
    #[must_use]
    pub fn new(
        ledger: Arc<dyn LedgerStore>,
        registry: Arc<LsmRegistry>,
        lcbp_key: [u8; 32],
    ) -> Self {
        Self {
            ledger,
            registry,
            mcp_hub: Arc::new(McpHub::new()),
            proactive: Arc::new(ProactiveSentinel::new()),
            lcbp_key,
            next_card_id: AtomicU64::new(10_000),
            next_frame_seq: AtomicU32::new(1),
            external_provider: None,
        }
    }

    /// Creates an [`AiRouter`] pre-loaded with the 3 default Ed25519-signed Wasmtime LSM plugins,
    /// the 6 built-in MCP connectors, and the Proactive Sentinel.
    pub fn with_default_ecosystem(
        ledger: Arc<dyn LedgerStore>,
        lcbp_key: [u8; 32],
    ) -> Result<Self, RouterError> {
        let registry = Arc::new(LsmRegistry::with_default_ecosystem()?);
        Ok(Self::new(ledger, registry, lcbp_key))
    }

    /// Replaces the shared [`McpHub`] instance (used by `liquid-gateway` so REST/WS MCP toggles
    /// immediately reflect inside intent routing).
    #[must_use]
    pub fn with_mcp_hub(mut self, mcp_hub: Arc<McpHub>) -> Self {
        self.mcp_hub = mcp_hub;
        self
    }

    /// Replaces the shared [`ProactiveSentinel`] instance.
    #[must_use]
    pub fn with_proactive(mut self, proactive: Arc<ProactiveSentinel>) -> Self {
        self.proactive = proactive;
        self
    }

    /// Attaches an optional cloud [`ExternalLlmProvider`] for Tier 3 fallback.
    #[must_use]
    pub fn with_external_provider(mut self, provider: Arc<dyn ExternalLlmProvider>) -> Self {
        self.external_provider = Some(provider);
        self
    }

    /// Returns the 32-byte ChaCha20-Poly1305 session key used for LCBP v0.1 framing.
    #[must_use]
    pub fn lcbp_key(&self) -> &[u8; 32] {
        &self.lcbp_key
    }

    /// Returns a reference to the underlying geo-spatial Wasmtime LSM registry.
    #[must_use]
    pub fn registry(&self) -> &LsmRegistry {
        &self.registry
    }

    /// Returns a reference to the underlying double-entry ledger store.
    #[must_use]
    pub fn ledger(&self) -> &dyn LedgerStore {
        self.ledger.as_ref()
    }

    /// Returns the shared [`McpHub`] used by the router.
    #[must_use]
    pub fn mcp_hub(&self) -> &Arc<McpHub> {
        &self.mcp_hub
    }

    /// Returns the shared [`ProactiveSentinel`] used by the router.
    #[must_use]
    pub fn proactive(&self) -> &Arc<ProactiveSentinel> {
        &self.proactive
    }

    /// Allocates the next monotonic card ID.
    #[must_use]
    pub fn allocate_card_id(&self) -> u64 {
        self.next_card_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Validates and encodes any [`CardSchema`] into a ChaCha20-Poly1305 authenticated LCBP v0.1 wire frame.
    pub fn encode_card_frame(
        &self,
        card: &CardSchema,
        stage_label: impl Into<String>,
    ) -> Result<EncodedLcbpFrame, RouterError> {
        CardValidator::validate(card)?;
        let init_frame = card_to_lcbp_frame(card)?;
        encode_wire_frame(
            &self.lcbp_key,
            &self.next_frame_seq,
            &init_frame,
            stage_label,
            0,
        )
    }

    /// Invokes a tool on a connected MCP server, compiles its structured output into a
    /// validated native [`CardSchema`] via [`McpUiCompiler`], and encodes an authentic LCBP frame.
    pub fn call_mcp_to_card(
        &self,
        server_id: &str,
        tool_name: &str,
        arguments: Value,
    ) -> Result<RouterResult, RouterError> {
        let started = Instant::now();
        let card_id = self.allocate_card_id();
        self.execute_mcp_tool_as_card(server_id, tool_name, arguments, card_id, started)
    }

    /// Routes a telegraphic command across Tier 0 → Tier 1 → optional Tier 3 → deterministic fallback.
    ///
    /// Never returns raw chat prose: every outcome produces a strictly validated [`CardSchema`]
    /// and real ChaCha20-Poly1305 authenticated LCBP v0.1 wire frames.
    pub fn route_intent(
        &self,
        user_id: &str,
        input: &str,
        prefs: &UserPreferences,
        timeline: Option<&LivingTimelineState>,
    ) -> Result<RouterResult, RouterError> {
        self.route_intent_with_deck(user_id, input, prefs, timeline, None)
    }

    /// Extended intent router accepting live [`ExecutionDeckState`] for the **Bilan du Jour** card.
    pub fn route_intent_with_deck(
        &self,
        user_id: &str,
        input: &str,
        prefs: &UserPreferences,
        timeline: Option<&LivingTimelineState>,
        execution_deck: Option<&ExecutionDeckState>,
    ) -> Result<RouterResult, RouterError> {
        let started = Instant::now();
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(RouterError::InvalidInput(
                "intent input must not be empty".to_string(),
            ));
        }

        let norm = normalize_telegraphic(trimmed);
        let tokens: Vec<&str> = norm.split_whitespace().collect();
        let card_id = self.next_card_id.fetch_add(1, Ordering::Relaxed);

        // Step 0: Direct structured chip commands (`mcp:<server>:<tool>[:<json>]` / `proactive.route.sheltered`)
        if let Some((server_id, tool_name, args)) = parse_direct_mcp_chip_command(trimmed) {
            return self.execute_mcp_tool_as_card(&server_id, &tool_name, args, card_id, started);
        }
        if trimmed == "proactive.route.sheltered" {
            return self.handle_tier1_transit(
                user_id,
                &["metro", "ligne", "1"],
                "metro ligne 1 abrite",
                timeline,
                card_id,
                started,
            );
        }

        // Step 0.5: Weather MCP Intent (`météo`, `temps à tokyo`, `pluie ce soir`, `météo new york`, `météo dakar`)
        if is_weather_query(&tokens, &norm) {
            let city = extract_weather_city(trimmed, &norm);
            return self.execute_mcp_tool_as_card(
                SERVER_WEATHER_GLOBAL,
                "get_forecast",
                json!({ "city": city }),
                card_id,
                started,
            );
        }

        // Online enrichment check: if user asks specifically for live transit (`ticket metro`, `navigo`, `gare ...`, `rentrer chez moi`),
        // enrich via Tier 1 Wasmtime `lsm.paris.transit_live`. Pure offline reflex still handles `gare ...` in liquid-core!
        let wants_tier1_transit = is_tier1_transit_query(&tokens, &norm);
        let has_knowledge_prefix = is_explicit_knowledge_prefix(&norm);

        // Step 0.75: Currency conversion enriched with live Frankfurter ECB FX rates (3s timeout + cached + offline fallback)
        if !wants_tier1_transit && !has_knowledge_prefix && is_currency_conversion_hint(&tokens) {
            let fx = liquid_mcp::get_fx_rates();
            let live_pairs = if fx.live { Some(fx.as_pairs()) } else { None };
            if let Some((card, matched_rule)) = liquid_core::try_evaluate_calculator_with_rates(
                trimmed,
                card_id,
                live_pairs.as_deref(),
            ) {
                let init_frame = card_to_lcbp_frame(&card)?;
                let encoded = encode_wire_frame(
                    &self.lcbp_key,
                    &self.next_frame_seq,
                    &init_frame,
                    format!("Tier0({matched_rule})"),
                    0,
                )?;
                return Ok(RouterResult {
                    tier: RoutingTier::Tier0Reflex,
                    card,
                    lcbp_frames: vec![encoded],
                    issued_challenge: None,
                    wasm_executions: Vec::new(),
                    latency_us: started.elapsed().as_micros() as u64,
                    matched_service_id: None,
                    summary: format!(
                        "Tier 0 FX calculator ({}, live={})",
                        matched_rule, fx.live
                    ),
                });
            }
        }

        // Step 1: Tier 0 On-Device Reflex (< 20 ms, zero Wasmtime / external calls)
        // Includes BillSplit, SubscriptionControl, DailyBriefing, QuickAgendaAdd, ScheduleTransit, BudgetPulse,
        // Deterministic Calculator (`0x11`), and Interactive Quiz / Guided Choice (`0x12`).
        if !wants_tier1_transit && !has_knowledge_prefix {
            let budget_remaining = self
                .ledger
                .get_balance_snapshot(user_id, &prefs.currency)
                .ok()
                .map(|snap| snap.remaining_to_live_minor);

            if let Some(reflex) = classify_offline_intent_with_deck(
                trimmed,
                prefs,
                timeline,
                execution_deck,
                budget_remaining,
                card_id,
            ) {
                let init_frame = card_to_lcbp_frame(&reflex.card)?;
                let encoded = encode_wire_frame(
                    &self.lcbp_key,
                    &self.next_frame_seq,
                    &init_frame,
                    format!("Tier0({})", reflex.matched_rule),
                    0,
                )?;
                return Ok(RouterResult {
                    tier: RoutingTier::Tier0Reflex,
                    card: reflex.card,
                    lcbp_frames: vec![encoded],
                    issued_challenge: None,
                    wasm_executions: Vec::new(),
                    latency_us: started.elapsed().as_micros() as u64,
                    matched_service_id: None,
                    summary: format!("Tier 0 reflex matched {}", reflex.matched_rule),
                });
            }
        }

        // Step 2A: Generative Knowledge Search (`qui est`, `c'est quoi`, `explique`, `compare ... vs ...`,
        // `comparatif`, curated entities like Champs-Élysées / Macron / Tour Eiffel / Tokyo / Système Solaire)
        if is_knowledge_query(trimmed, &tokens, &norm) {
            return self.handle_mcp_knowledge(trimmed, card_id, started);
        }

        // Step 2B: Direct MCP App Connectors (Gmail/Calendar, Flights, GitHub PRs, Spotify)
        if is_email_query(&tokens, &norm) {
            return self.execute_mcp_tool_as_card(
                SERVER_GOOGLE_WORKSPACE,
                "list_priority_emails",
                json!({}),
                card_id,
                started,
            );
        }

        if is_calendar_slots_query(&norm) {
            return self.execute_mcp_tool_as_card(
                SERVER_GOOGLE_WORKSPACE,
                "check_calendar_slots",
                json!({}),
                card_id,
                started,
            );
        }

        if is_flight_query(&tokens, &norm) {
            let code = extract_flight_code(trimmed).unwrap_or_else(|| "AF274".to_string());
            return self.execute_mcp_tool_as_card(
                SERVER_TRAVEL_FLIGHTS,
                "get_flight_status",
                json!({ "flight_code": code }),
                card_id,
                started,
            );
        }

        if is_github_query(&tokens, &norm) {
            return self.execute_mcp_tool_as_card(
                SERVER_DEV_GITHUB,
                "list_open_prs",
                json!({}),
                card_id,
                started,
            );
        }

        if is_spotify_query(&tokens, &norm) {
            return self.handle_mcp_spotify(card_id, started);
        }

        // Step 2C: Tier 1 Fast UI Structuring (< 250 ms, Wasmtime LSM + Ledger TX_CHALLENGE)
        if is_p2p_transfer_query(&tokens) {
            return self.handle_tier1_p2p_transfer(
                user_id, trimmed, &tokens, &norm, prefs, card_id, started,
            );
        }

        if is_dining_query(&tokens, &norm) {
            return self.handle_tier1_dining(user_id, &norm, prefs, card_id, started);
        }

        if wants_tier1_transit {
            return self.handle_tier1_transit(user_id, &tokens, &norm, timeline, card_id, started);
        }

        if is_price_comparison_query(&tokens, &norm) {
            return self.handle_tier1_price_comparison(user_id, &norm, card_id, started);
        }

        if is_direct_pay_query(&tokens) {
            return self.handle_tier1_direct_pay(user_id, &tokens, &norm, prefs, card_id, started);
        }

        // Step 2D: Any remaining question ending with `?` -> Knowledge Search (`mcp.knowledge.wiki`)
        if trimmed.ends_with('?') {
            return self.handle_mcp_knowledge(trimmed, card_id, started);
        }

        // Step 3: Optional Cloud LLM provider (only when explicitly configured)
        if let Some(provider) = &self.external_provider {
            if provider.is_configured() {
                let services: Vec<String> = self
                    .registry
                    .list_manifests()
                    .into_iter()
                    .map(|m| m.service_id.clone())
                    .collect();
                let req = ExternalLlmRequest {
                    prompt: trimmed.to_string(),
                    user_preferences: prefs.clone(),
                    available_services: services,
                    card_id,
                    context_hint: timeline.and_then(|t| t.delay_alert.clone()),
                };
                if let Ok(resp) = provider.synthesize_card(&req) {
                    if CardValidator::validate(&resp.card).is_ok() {
                        let init_frame = card_to_lcbp_frame(&resp.card)?;
                        let encoded = encode_wire_frame(
                            &self.lcbp_key,
                            &self.next_frame_seq,
                            &init_frame,
                            format!("Tier3({})", resp.provider_name),
                            0,
                        )?;
                        return Ok(RouterResult {
                            tier: RoutingTier::Tier3ExternalLlm,
                            card: resp.card,
                            lcbp_frames: vec![encoded],
                            issued_challenge: None,
                            wasm_executions: Vec::new(),
                            latency_us: started.elapsed().as_micros() as u64,
                            matched_service_id: None,
                            summary: format!(
                                "Tier 3 synthesized via {}/{}",
                                resp.provider_name, resp.model_name
                            ),
                        });
                    }
                }
            }
        }

        // Step 4: Deterministic telegraphic fallback card (strictly valid CardSchema, never raw chat!)
        self.handle_telegraphic_fallback(trimmed, prefs, card_id, started)
    }

    /// Processes a Tier 2 L'Œil multimodal vision scene into a progressive authenticated LCBP stream.
    pub fn process_vision_scene(
        &self,
        user_id: &str,
        scene: VisionSceneKind,
        note: Option<&str>,
        prefs: &UserPreferences,
    ) -> Result<VisionStreamResult, RouterError> {
        let card_id = self.next_card_id.fetch_add(1, Ordering::Relaxed);
        run_vision_pipeline(
            user_id,
            scene,
            note,
            prefs,
            card_id,
            self.ledger.as_ref(),
            self.registry.as_ref(),
            &self.lcbp_key,
            &self.next_frame_seq,
        )
    }

    /// Applies an in-place Direct Voice Mutation to an active card and returns the patch,
    /// updated validated card, and real LCBP v0.1 `ComponentPatch` frame.
    pub fn apply_voice_mutation(
        &self,
        card: &CardSchema,
        command: &str,
    ) -> Result<Option<(CardPatch, CardSchema, EncodedLcbpFrame)>, RouterError> {
        let Some(patch) = mutate_card_voice(card, command) else {
            return Ok(None);
        };
        let mut updated = card.clone();
        updated.apply_patch(&patch)?;
        let lcbp_frame = patch_to_lcbp_frame(&patch)?;
        let encoded = encode_wire_frame(
            &self.lcbp_key,
            &self.next_frame_seq,
            &lcbp_frame,
            "ComponentPatch(VoiceMutation)",
            0,
        )?;
        Ok(Some((patch, updated, encoded)))
    }

    /// Issues a real server-attested P2P `TX_CHALLENGE` in `liquid-ledger` (`rail = "Transfert instantané"`)
    /// and materializes a sleek P2P transfer card (`HeaderStat` + locked `VerifiedPayTrigger`).
    pub fn create_p2p_transfer(
        &self,
        user_id: &str,
        recipient_name: &str,
        amount_minor: i64,
        currency: &str,
        memo: Option<&str>,
    ) -> Result<RouterResult, RouterError> {
        let started = Instant::now();
        let recipient = recipient_name.trim();
        if recipient.is_empty() {
            return Err(RouterError::InvalidInput(
                "recipient_name must not be empty".to_string(),
            ));
        }
        if amount_minor <= 0 {
            return Err(RouterError::InvalidInput(
                "amount_minor must be positive".to_string(),
            ));
        }
        let currency = if currency.len() == 3 && currency.bytes().all(|b| b.is_ascii_uppercase()) {
            currency.to_string()
        } else {
            "EUR".to_string()
        };
        let card_id = self.next_card_id.fetch_add(1, Ordering::Relaxed);
        self.build_p2p_transfer_result(
            user_id,
            recipient,
            amount_minor,
            &currency,
            memo,
            card_id,
            started,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_tier1_p2p_transfer(
        &self,
        user_id: &str,
        original_input: &str,
        tokens: &[&str],
        norm: &str,
        prefs: &UserPreferences,
        card_id: u64,
        started: Instant,
    ) -> Result<RouterResult, RouterError> {
        let amount_minor = extract_numeric_tokens(norm)
            .first()
            .map(|&v| (v * 100.0).round() as i64)
            .filter(|&v| v > 0)
            .unwrap_or(2_000);

        // First try matching one of the user's frequent contacts (preserves French accents like "Léo").
        let matched_contact = prefs
            .frequent_contacts
            .iter()
            .find(|c| {
                let norm_c = normalize_telegraphic(c);
                tokens.iter().any(|&t| t == norm_c)
            })
            .cloned();

        let recipient_name = if let Some(contact) = matched_contact {
            contact
        } else {
            let candidate = original_input
                .split_whitespace()
                .find(|raw| {
                    let low = normalize_telegraphic(raw);
                    let clean = low.trim_matches(|c: char| !c.is_ascii_alphabetic());
                    !clean.is_empty()
                        && !matches!(
                            clean,
                            "envoyer"
                                | "envoie"
                                | "virer"
                                | "vire"
                                | "virement"
                                | "transfert"
                                | "transferer"
                                | "rembourser"
                                | "rembourse"
                                | "a"
                                | "pour"
                                | "vers"
                                | "euros"
                                | "euro"
                                | "eur"
                                | "e"
                        )
                })
                .unwrap_or("Camille");
            let mut chars = candidate.chars();
            match chars.next() {
                None => "Camille".to_string(),
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
            }
        };

        let currency = if prefs.currency.len() == 3 {
            prefs.currency.clone()
        } else {
            "EUR".to_string()
        };

        self.build_p2p_transfer_result(
            user_id,
            &recipient_name,
            amount_minor,
            &currency,
            None,
            card_id,
            started,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn build_p2p_transfer_result(
        &self,
        user_id: &str,
        recipient_name: &str,
        amount_minor: i64,
        currency: &str,
        memo: Option<&str>,
        card_id: u64,
        started: Instant,
    ) -> Result<RouterResult, RouterError> {
        let slug: String = normalize_telegraphic(recipient_name)
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        let merchant_id = if slug.is_empty() {
            "p2p_contact".to_string()
        } else {
            format!("p2p_{slug}")
        };

        let challenge = self.ledger.issue_tx_challenge(
            user_id,
            &merchant_id,
            recipient_name,
            amount_minor,
            currency,
            PaymentRailKind::SepaInstant,
        )?;

        let mut pay_trigger = verified_pay_from_challenge(&challenge);
        pay_trigger.rail = "Transfert instantané".to_string();

        let amount_fmt = format_minor_currency(amount_minor, currency);
        let cleaned_memo = memo.map(str::trim).filter(|m| !m.is_empty());
        let subtitle = match cleaned_memo {
            Some(m) => format!("Transfert instantané · {m}"),
            None => "Transfert instantané sans frais · Maintenez pour envoyer".to_string(),
        };

        let card = CardSchema {
            card_id,
            title: format!("Virement · {recipient_name}"),
            subtitle: Some(subtitle),
            layer: CardLayer::EphemeralStack,
            master_kind: None,
            tone: SemanticTone::Finance,
            ttl_seconds: Some(120),
            revision: 1,
            nodes: vec![
                PrimitiveNode::HeaderStat(HeaderStat {
                    title: format!("Vers {recipient_name}"),
                    value: amount_fmt.clone(),
                    unit: Some("Transfert instantané".to_string()),
                    delta_badge: Some("Sans frais · Bénéficiaire vérifié".to_string()),
                    tone: SemanticTone::Finance,
                }),
                PrimitiveNode::VerifiedPayTrigger(pay_trigger),
                PrimitiveNode::ActionChipRow(ActionChipRow {
                    chips: vec![
                        ActionChip {
                            id: "chip_p2p_share".to_string(),
                            label: "Partager le reçu".to_string(),
                            intent_command: format!("share:p2p:{card_id}"),
                            tone: SemanticTone::Action,
                        },
                        ActionChip {
                            id: "chip_p2p_cancel".to_string(),
                            label: "Annuler".to_string(),
                            intent_command: format!("dismiss:{card_id}"),
                            tone: SemanticTone::Neutral,
                        },
                    ],
                }),
            ],
        };

        CardValidator::validate(&card)?;
        let init_frame = card_to_lcbp_frame(&card)?;
        let tx_frame = LcbpFrame::new(
            FrameType::TxChallenge,
            card_id,
            serde_json::to_vec(&challenge)?,
        );
        let lcbp_frames = vec![
            encode_wire_frame(
                &self.lcbp_key,
                &self.next_frame_seq,
                &init_frame,
                "Tier1(CardInit:p2p_transfer)",
                0,
            )?,
            encode_wire_frame(
                &self.lcbp_key,
                &self.next_frame_seq,
                &tx_frame,
                "Tier1(TxChallenge:p2p_transfer)",
                0,
            )?,
        ];

        Ok(RouterResult {
            tier: RoutingTier::Tier1FastStructuring,
            card,
            lcbp_frames,
            issued_challenge: Some(challenge),
            wasm_executions: Vec::new(),
            latency_us: started.elapsed().as_micros() as u64,
            matched_service_id: None,
            summary: format!("Tier 1 P2P transfer TX_CHALLENGE to {recipient_name} ({amount_fmt})"),
        })
    }

    fn handle_tier1_dining(
        &self,
        user_id: &str,
        norm: &str,
        prefs: &UserPreferences,
        card_id: u64,
        started: Instant,
    ) -> Result<RouterResult, RouterError> {
        // Parse explicit budget from query (e.g. `resto 15e 5min`) or fall back to user lunch budget.
        let nums = extract_numeric_tokens(norm);
        let requested_eur = nums
            .first()
            .map(|&v| v.round() as i32)
            .filter(|&v| v > 0)
            .unwrap_or((prefs.lunch_budget_minor / 100) as i32);

        // Ensure Wasmtime returns at least 2 comparable options for OptionSelector (2..=4 invariant).
        let wasm_budget_param = if requested_eur > 0 && requested_eur < 15 {
            15
        } else {
            requested_eur
        };

        let avail_exec = self.registry.invoke(
            SERVICE_BISTRO_PARIS,
            "check_table_availability",
            wasm_budget_param,
        )?;
        let draft_exec = self
            .registry
            .invoke(SERVICE_BISTRO_PARIS, "order_item", 0)?;

        let spots = avail_exec
            .output_json
            .get("spots")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let user_diet_norm: Vec<String> = prefs
            .dietary
            .iter()
            .map(|d| normalize_telegraphic(d))
            .collect();

        let mut options = Vec::new();
        let mut markers = Vec::new();
        let mut selected_id = None;

        for (idx, spot) in spots.iter().take(4).enumerate() {
            let id = spot
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("spot")
                .to_string();
            let name = spot
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("Bistro Paris")
                .to_string();
            let price_minor = spot
                .get("price_minor")
                .and_then(|v| v.as_i64())
                .unwrap_or(1_400);
            let walk_min = spot
                .get("walk_minutes")
                .and_then(|v| v.as_u64())
                .unwrap_or(5) as u16;
            let wait_min = spot
                .get("wait_minutes")
                .and_then(|v| v.as_u64())
                .unwrap_or(4);
            let lat = spot.get("lat").and_then(|v| v.as_f64()).unwrap_or(48.8575);
            let lng = spot.get("lng").and_then(|v| v.as_f64()).unwrap_or(2.3584);

            let tags: Vec<String> = spot
                .get("dietary_tags")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|t| t.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            let diet_match = user_diet_norm.iter().any(|d| {
                tags.iter()
                    .any(|t| normalize_telegraphic(t) == *d)
            });

            if selected_id.is_none() {
                selected_id = Some(id.clone());
            }

            let price_fmt = format_minor_currency(price_minor, "EUR");
            let badge = if diet_match && price_minor <= prefs.lunch_budget_minor {
                Some("100% compatible · Budget OK".to_string())
            } else {
                Some(tags.join(" · "))
            };

            options.push(SelectableOption {
                id: id.clone(),
                title: name.clone(),
                subtitle: Some(format!("{walk_min} min à pied · Attente {wait_min} min")),
                badge,
                metric: Some(price_fmt.clone()),
                price_minor: Some(price_minor),
                currency: Some("EUR".to_string()),
            });

            markers.push(MapMarker {
                id: format!("mk_{id}"),
                label: name,
                lat,
                lng,
                eta_min: Some(walk_min),
                price_label: Some(price_fmt),
                highlight: idx == 0,
            });
        }

        // Issue real server-attested TX_CHALLENGE from the Wasmtime draft checkout intent
        let draft = &draft_exec.output_json;
        let merchant_id = draft
            .get("merchant_id")
            .and_then(|v| v.as_str())
            .unwrap_or("miznon_marais");
        let merchant_name = draft
            .get("merchant_name")
            .and_then(|v| v.as_str())
            .unwrap_or("Miznon Marais")
            .to_string();
        let item_label = draft
            .get("item")
            .and_then(|v| v.as_str())
            .unwrap_or("Formule Déjeuner Express")
            .to_string();
        let amount_minor = draft
            .get("amount_minor")
            .and_then(|v| v.as_i64())
            .unwrap_or(1_400);

        let challenge = self.ledger.issue_tx_challenge(
            user_id,
            merchant_id,
            &merchant_name,
            amount_minor,
            "EUR",
            PaymentRailKind::ApplePay,
        )?;

        let diet_label = prefs.dietary.join(", ");
        let budget_fmt = format_minor_currency(i64::from(requested_eur) * 100, "EUR");

        let card = CardSchema {
            card_id,
            title: format!("Déjeuner Express · ≤ {budget_fmt}"),
            subtitle: Some(format!(
                "Sélection {diet_label} · {merchant_name} ({item_label})"
            )),
            layer: CardLayer::EphemeralStack,
            master_kind: None,
            tone: SemanticTone::Finance,
            ttl_seconds: Some(600),
            revision: 1,
            nodes: vec![
                PrimitiveNode::HeaderStat(HeaderStat {
                    title: merchant_name.to_string(),
                    value: format_minor_currency(amount_minor, "EUR"),
                    unit: Some("retrait 9 min".to_string()),
                    delta_badge: Some(format!("{} adresses à moins de 6 min", options.len())),
                    tone: SemanticTone::Finance,
                }),
                PrimitiveNode::SpatialMiniMap(SpatialMiniMap {
                    center_lat: 48.8575,
                    center_lng: 2.3584,
                    zoom: 15.2,
                    route_polyline: vec![
                        GeoPoint {
                            lat: 48.8566,
                            lng: 2.3522,
                        },
                        GeoPoint {
                            lat: 48.8575,
                            lng: 2.3584,
                        },
                    ],
                    markers,
                }),
                PrimitiveNode::OptionSelector(OptionSelector {
                    prompt: format!("Sélection vérifiée ({diet_label})"),
                    selected_id,
                    options,
                }),
                PrimitiveNode::VerifiedPayTrigger(verified_pay_from_challenge(&challenge)),
                PrimitiveNode::ActionChipRow(ActionChipRow {
                    chips: vec![
                        ActionChip {
                            id: "chip_gluten_free".to_string(),
                            label: "Sans gluten".to_string(),
                            intent_command: "sans gluten".to_string(),
                            tone: SemanticTone::Action,
                        },
                        ActionChip {
                            id: "chip_split_lunch".to_string(),
                            label: "Partager à 2".to_string(),
                            intent_command: "split 28 2".to_string(),
                            tone: SemanticTone::Finance,
                        },
                    ],
                }),
            ],
        };

        CardValidator::validate(&card)?;

        let init_frame = card_to_lcbp_frame(&card)?;
        let tx_frame = LcbpFrame::new(
            FrameType::TxChallenge,
            card_id,
            serde_json::to_vec(&challenge)?,
        );
        let lcbp_frames = vec![
            encode_wire_frame(
                &self.lcbp_key,
                &self.next_frame_seq,
                &init_frame,
                "Tier1(CardInit:bistro_express)",
                0,
            )?,
            encode_wire_frame(
                &self.lcbp_key,
                &self.next_frame_seq,
                &tx_frame,
                "Tier1(TxChallenge:bistro_express)",
                0,
            )?,
        ];

        Ok(RouterResult {
            tier: RoutingTier::Tier1FastStructuring,
            card,
            lcbp_frames,
            issued_challenge: Some(challenge),
            wasm_executions: vec![avail_exec, draft_exec],
            latency_us: started.elapsed().as_micros() as u64,
            matched_service_id: Some(SERVICE_BISTRO_PARIS.to_string()),
            summary: format!(
                "Tier 1 Wasmtime {SERVICE_BISTRO_PARIS} + TX_CHALLENGE for {merchant_name}"
            ),
        })
    }

    fn handle_tier1_transit(
        &self,
        user_id: &str,
        tokens: &[&str],
        norm: &str,
        timeline: Option<&LivingTimelineState>,
        card_id: u64,
        started: Instant,
    ) -> Result<RouterResult, RouterError> {
        let delay_exec = self
            .registry
            .invoke(SERVICE_TRANSIT_PARIS, "check_line_delays", 0)?;

        let wants_ticket = tokens.iter().any(|&t| {
            matches!(
                t,
                "ticket" | "tickets" | "navigo" | "billet" | "metro" | "acheter" | "buy"
            )
        });
        let qty: i32 = extract_numeric_tokens(norm)
            .first()
            .map(|&v| v.round() as i32)
            .filter(|&v| (1..=2).contains(&v))
            .unwrap_or(1);

        let ticket_exec = self
            .registry
            .invoke(SERVICE_TRANSIT_PARIS, "buy_transit_ticket", qty)?;

        let delay_json = &delay_exec.output_json;
        let delay_min = delay_json
            .get("delay_minutes")
            .and_then(|v| v.as_i64())
            .unwrap_or(12);
        let hub = delay_json
            .get("hub")
            .and_then(|v| v.as_str())
            .unwrap_or("Gare de Lyon");
        let cause = delay_json
            .get("cause")
            .and_then(|v| v.as_str())
            .unwrap_or("Incident de signalisation à Châtelet - Les Halles");
        let margin_min = delay_json
            .get("recalculated_departure_margin_min")
            .and_then(|v| v.as_i64())
            .unwrap_or(6);
        let alt_line = delay_json
            .pointer("/alternative_route/line")
            .and_then(|v| v.as_str())
            .unwrap_or("Ligne 1");
        let alt_eta = delay_json
            .pointer("/alternative_route/eta_minutes")
            .and_then(|v| v.as_u64())
            .unwrap_or(18);

        let ticket_json = &ticket_exec.output_json;
        let ticket_merchant_id = ticket_json
            .get("merchant_id")
            .and_then(|v| v.as_str())
            .unwrap_or("idfm_navigo");
        let ticket_merchant_name = ticket_json
            .get("merchant_name")
            .and_then(|v| v.as_str())
            .unwrap_or("Île-de-France Mobilités");
        let ticket_product = ticket_json
            .get("product")
            .and_then(|v| v.as_str())
            .unwrap_or("Ticket t+ Métro / RER Zone 1");
        let ticket_amount_minor = ticket_json
            .get("amount_minor")
            .and_then(|v| v.as_i64())
            .unwrap_or(215);

        let challenge = self.ledger.issue_tx_challenge(
            user_id,
            ticket_merchant_id,
            ticket_merchant_name,
            ticket_amount_minor,
            "EUR",
            PaymentRailKind::ApplePay,
        )?;

        let target_time = extract_time_hhmm(norm).unwrap_or_else(|| "18:00".to_string());
        let tl = timeline
            .cloned()
            .unwrap_or_else(LivingTimelineState::demo_default);

        let mut nodes = vec![
            PrimitiveNode::HeaderStat(HeaderStat {
                title: if wants_ticket {
                    ticket_product.to_string()
                } else {
                    format!("{hub} · {target_time}")
                },
                value: if wants_ticket {
                    format_minor_currency(ticket_amount_minor, "EUR")
                } else {
                    format!("+{delay_min} min")
                },
                unit: Some(if wants_ticket {
                    "NFC Navigo prêt".to_string()
                } else {
                    format!("RER A · Marge {margin_min} min")
                }),
                delta_badge: Some(format!("{alt_line} normale · {alt_eta} min")),
                tone: SemanticTone::Alert,
            }),
            PrimitiveNode::AlertBanner(AlertBanner {
                tone: SemanticTone::Alert,
                title: format!("RER A perturbé (+{delay_min} min) · {hub}"),
                message: format!(
                    "{cause}. Basculez sur {alt_line} ({alt_eta} min) pour sécuriser votre départ."
                ),
                action_label: Some("Décaler +15 min".to_string()),
                action_intent: Some("timeline:shift:evt_tgv_lyon".to_string()),
            }),
            PrimitiveNode::TimeSlotPicker(TimeSlotPicker {
                date_label: "Départs recommandés".to_string(),
                selected_slot_id: Some("slot_l1_1715".to_string()),
                slots: vec![
                    TimeSlot {
                        id: "slot_l1_1715".to_string(),
                        time_label: "17:15".to_string(),
                        margin_label: Some(format!("{alt_line} · +27 min marge")),
                        conflict: false,
                        recommended: true,
                    },
                    TimeSlot {
                        id: "slot_l1_1730".to_string(),
                        time_label: "17:30".to_string(),
                        margin_label: Some(format!("{alt_line} · +12 min marge")),
                        conflict: false,
                        recommended: false,
                    },
                    TimeSlot {
                        id: "slot_rera_1735".to_string(),
                        time_label: "17:35".to_string(),
                        margin_label: Some(format!("RER A · +{delay_min} min retard")),
                        conflict: true,
                        recommended: false,
                    },
                ],
            }),
            PrimitiveNode::VerifiedPayTrigger(verified_pay_from_challenge(&challenge)),
        ];

        if !wants_ticket {
            nodes.push(PrimitiveNode::TimelineStream(TimelineStream {
                current_time_label: tl.current_time_label,
                delay_alert: Some(format!("RER A +{delay_min} min ({cause})")),
                events: tl.events,
            }));
        }

        nodes.push(PrimitiveNode::ActionChipRow(ActionChipRow {
            chips: vec![
                ActionChip {
                    id: "chip_demain_matin".to_string(),
                    label: "Plutôt demain matin".to_string(),
                    intent_command: "plutôt demain matin".to_string(),
                    tone: SemanticTone::Action,
                },
                ActionChip {
                    id: "chip_notify".to_string(),
                    label: "Prévenir contact".to_string(),
                    intent_command: "timeline:notify:evt_tgv_lyon".to_string(),
                    tone: SemanticTone::Alert,
                },
            ],
        }));

        let card = CardSchema {
            card_id,
            title: if wants_ticket {
                format!("Titre de transport · {ticket_product}")
            } else {
                format!("Trajet · {hub} ({target_time})")
            },
            subtitle: Some(format!(
                "{alt_line} recommandée · Ticket {} prêt",
                format_minor_currency(ticket_amount_minor, "EUR")
            )),
            layer: CardLayer::EphemeralStack,
            master_kind: None,
            tone: SemanticTone::Alert,
            ttl_seconds: Some(600),
            revision: 1,
            nodes,
        };

        CardValidator::validate(&card)?;
        let init_frame = card_to_lcbp_frame(&card)?;
        let tx_frame = LcbpFrame::new(
            FrameType::TxChallenge,
            card_id,
            serde_json::to_vec(&challenge)?,
        );
        let lcbp_frames = vec![
            encode_wire_frame(
                &self.lcbp_key,
                &self.next_frame_seq,
                &init_frame,
                "Tier1(CardInit:transit_live)",
                0,
            )?,
            encode_wire_frame(
                &self.lcbp_key,
                &self.next_frame_seq,
                &tx_frame,
                "Tier1(TxChallenge:idfm_navigo)",
                0,
            )?,
        ];

        Ok(RouterResult {
            tier: RoutingTier::Tier1FastStructuring,
            card,
            lcbp_frames,
            issued_challenge: Some(challenge),
            wasm_executions: vec![delay_exec, ticket_exec],
            latency_us: started.elapsed().as_micros() as u64,
            matched_service_id: Some(SERVICE_TRANSIT_PARIS.to_string()),
            summary: format!("Tier 1 Wasmtime {SERVICE_TRANSIT_PARIS} live transit + ticket"),
        })
    }

    fn handle_tier1_price_comparison(
        &self,
        user_id: &str,
        norm: &str,
        card_id: u64,
        started: Instant,
    ) -> Result<RouterResult, RouterError> {
        let store_price_cents: i32 = extract_numeric_tokens(norm)
            .first()
            .map(|&v| (v * 100.0).round() as i32)
            .filter(|&c| c > 0)
            .unwrap_or(34_900);

        let exec = self.registry.invoke(
            SERVICE_RETAIL_ORACLE,
            "compare_price_history",
            store_price_cents,
        )?;
        let out = &exec.output_json;

        let product_name = out
            .get("product_name")
            .and_then(|v| v.as_str())
            .unwrap_or("Sony WH-1000XM5")
            .to_string();
        let store_minor = out
            .get("store_price_minor")
            .and_then(|v| v.as_i64())
            .unwrap_or(i64::from(store_price_cents));
        let best_online_minor = out
            .get("best_online_minor")
            .and_then(|v| v.as_i64())
            .unwrap_or(27_900);
        let savings_minor = out
            .get("savings_minor")
            .and_then(|v| v.as_i64())
            .unwrap_or((store_minor - best_online_minor).max(0));
        let currency = out
            .get("currency")
            .and_then(|v| v.as_str())
            .unwrap_or("EUR")
            .to_string();
        let merchant_id = out
            .pointer("/verified_best_offer/merchant_id")
            .and_then(|v| v.as_str())
            .unwrap_or("fnac_direct");
        let merchant_name = out
            .pointer("/verified_best_offer/merchant_name")
            .and_then(|v| v.as_str())
            .unwrap_or("Fnac Direct");
        let single_use_card_ready = out
            .get("single_use_card_ready")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        let price_history: Vec<PriceHistoryPoint> = out
            .get("price_history")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|pt| {
                        Some(PriceHistoryPoint {
                            date_label: pt.get("month")?.as_str()?.to_string(),
                            price_minor: pt.get("price_minor")?.as_i64()?,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let challenge = self.ledger.issue_tx_challenge(
            user_id,
            merchant_id,
            merchant_name,
            best_online_minor,
            &currency,
            PaymentRailKind::VirtualCardBaaS,
        )?;

        let savings_fmt = format_minor_currency(savings_minor, &currency);
        let best_fmt = format_minor_currency(best_online_minor, &currency);
        let store_fmt = format_minor_currency(store_minor, &currency);

        let card = CardSchema {
            card_id,
            title: format!("Comparateur · {product_name}"),
            subtitle: Some(format!(
                "Rayon {store_fmt} vs {merchant_name} {best_fmt} · Économie {savings_fmt}"
            )),
            layer: CardLayer::EphemeralStack,
            master_kind: None,
            tone: SemanticTone::Finance,
            ttl_seconds: Some(900),
            revision: 1,
            nodes: vec![
                PrimitiveNode::HeaderStat(HeaderStat {
                    title: format!("Meilleure offre ({merchant_name})"),
                    value: best_fmt.clone(),
                    unit: Some(format!("-{savings_fmt}")),
                    delta_badge: Some("Meilleur tarif vérifié · Livraison demain 14h".to_string()),
                    tone: SemanticTone::Finance,
                }),
                PrimitiveNode::PriceComparator(PriceComparator {
                    product_name,
                    store_price_minor: store_minor,
                    best_online_minor,
                    currency: currency.clone(),
                    merchant_online: merchant_name.to_string(),
                    price_history,
                    single_use_card_ready,
                }),
                PrimitiveNode::VerifiedPayTrigger(verified_pay_from_challenge(&challenge)),
                PrimitiveNode::ActionChipRow(ActionChipRow {
                    chips: vec![
                        ActionChip {
                            id: "chip_virtual_card".to_string(),
                            label: format!("Carte usage unique {best_fmt}"),
                            intent_command: format!(
                                "virtual_card:issue:{merchant_name}:{best_online_minor}"
                            ),
                            tone: SemanticTone::Finance,
                        },
                        ActionChip {
                            id: "chip_alert_drop".to_string(),
                            label: "Alerte prix".to_string(),
                            intent_command: "price_alert:sony_xm5:26900".to_string(),
                            tone: SemanticTone::Action,
                        },
                    ],
                }),
            ],
        };

        CardValidator::validate(&card)?;
        let init_frame = card_to_lcbp_frame(&card)?;
        let tx_frame = LcbpFrame::new(
            FrameType::TxChallenge,
            card_id,
            serde_json::to_vec(&challenge)?,
        );
        let lcbp_frames = vec![
            encode_wire_frame(
                &self.lcbp_key,
                &self.next_frame_seq,
                &init_frame,
                "Tier1(CardInit:price_oracle)",
                0,
            )?,
            encode_wire_frame(
                &self.lcbp_key,
                &self.next_frame_seq,
                &tx_frame,
                "Tier1(TxChallenge:price_oracle)",
                0,
            )?,
        ];

        Ok(RouterResult {
            tier: RoutingTier::Tier1FastStructuring,
            card,
            lcbp_frames,
            issued_challenge: Some(challenge),
            wasm_executions: vec![exec],
            latency_us: started.elapsed().as_micros() as u64,
            matched_service_id: Some(SERVICE_RETAIL_ORACLE.to_string()),
            summary: format!("Tier 1 Wasmtime {SERVICE_RETAIL_ORACLE} comparison + TX_CHALLENGE"),
        })
    }

    fn handle_tier1_direct_pay(
        &self,
        user_id: &str,
        tokens: &[&str],
        norm: &str,
        prefs: &UserPreferences,
        card_id: u64,
        started: Instant,
    ) -> Result<RouterResult, RouterError> {
        let amount_minor = extract_numeric_tokens(norm)
            .first()
            .map(|&v| (v * 100.0).round() as i64)
            .filter(|&v| v > 0)
            .unwrap_or(1_250);

        let merchant_raw = tokens
            .iter()
            .rev()
            .find(|&&t| {
                !matches!(
                    t,
                    "payer" | "pay" | "regler" | "euros" | "eur" | "a" | "pour"
                ) && t.chars().any(|c| c.is_ascii_alphabetic())
            })
            .copied()
            .unwrap_or("Boulangerie");

        let merchant_name = {
            let mut chars = merchant_raw.chars();
            match chars.next() {
                None => "Commerçant".to_string(),
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
            }
        };
        let merchant_id = format!("mrc_{}", merchant_raw.to_ascii_lowercase());
        let currency = if prefs.currency.len() == 3 {
            prefs.currency.clone()
        } else {
            "EUR".to_string()
        };

        let challenge = self.ledger.issue_tx_challenge(
            user_id,
            &merchant_id,
            &merchant_name,
            amount_minor,
            &currency,
            PaymentRailKind::ApplePay,
        )?;

        let amount_fmt = format_minor_currency(amount_minor, &currency);
        let card = CardSchema {
            card_id,
            title: format!("Paiement · {merchant_name}"),
            subtitle: Some("Paiement sécurisé · Maintenez pour confirmer".to_string()),
            layer: CardLayer::EphemeralStack,
            master_kind: None,
            tone: SemanticTone::Finance,
            ttl_seconds: Some(120),
            revision: 1,
            nodes: vec![
                PrimitiveNode::HeaderStat(HeaderStat {
                    title: merchant_name.clone(),
                    value: amount_fmt.clone(),
                    unit: Some("Apple Pay · Instantané".to_string()),
                    delta_badge: Some("Montant vérifié · Confirmation biométrique".to_string()),
                    tone: SemanticTone::Finance,
                }),
                PrimitiveNode::VerifiedPayTrigger(verified_pay_from_challenge(&challenge)),
                PrimitiveNode::ActionChipRow(ActionChipRow {
                    chips: vec![
                        ActionChip {
                            id: "chip_split_direct".to_string(),
                            label: "Partager en 2".to_string(),
                            intent_command: format!(
                                "split {:.2} 2",
                                (amount_minor as f64) / 100.0
                            ),
                            tone: SemanticTone::Action,
                        },
                        ActionChip {
                            id: "chip_cancel_pay".to_string(),
                            label: "Annuler".to_string(),
                            intent_command: format!("dismiss:{card_id}"),
                            tone: SemanticTone::Neutral,
                        },
                    ],
                }),
            ],
        };

        CardValidator::validate(&card)?;
        let init_frame = card_to_lcbp_frame(&card)?;
        let tx_frame = LcbpFrame::new(
            FrameType::TxChallenge,
            card_id,
            serde_json::to_vec(&challenge)?,
        );
        let lcbp_frames = vec![
            encode_wire_frame(
                &self.lcbp_key,
                &self.next_frame_seq,
                &init_frame,
                "Tier1(CardInit:direct_pay)",
                0,
            )?,
            encode_wire_frame(
                &self.lcbp_key,
                &self.next_frame_seq,
                &tx_frame,
                "Tier1(TxChallenge:direct_pay)",
                0,
            )?,
        ];

        Ok(RouterResult {
            tier: RoutingTier::Tier1FastStructuring,
            card,
            lcbp_frames,
            issued_challenge: Some(challenge),
            wasm_executions: Vec::new(),
            latency_us: started.elapsed().as_micros() as u64,
            matched_service_id: None,
            summary: format!("Tier 1 direct payment TX_CHALLENGE for {merchant_name} ({amount_fmt})"),
        })
    }

    fn handle_telegraphic_fallback(
        &self,
        original_input: &str,
        prefs: &UserPreferences,
        card_id: u64,
        started: Instant,
    ) -> Result<RouterResult, RouterError> {
        let card = CardSchema {
            card_id,
            title: format!("Suggestions · {original_input}"),
            subtitle: Some(format!(
                "Autour de {} · Actions rapides",
                prefs.home_address
            )),
            layer: CardLayer::EphemeralStack,
            master_kind: None,
            tone: SemanticTone::Action,
            ttl_seconds: Some(300),
            revision: 1,
            nodes: vec![
                PrimitiveNode::HeaderStat(HeaderStat {
                    title: "Actions recommandées".to_string(),
                    value: "4 options".to_string(),
                    unit: Some("en un geste".to_string()),
                    delta_badge: Some("Adapté à vos préférences".to_string()),
                    tone: SemanticTone::Action,
                }),
                PrimitiveNode::AlertBanner(AlertBanner {
                    tone: SemanticTone::Neutral,
                    title: "Que souhaitez-vous faire ?".to_string(),
                    message: format!(
                        "Choisissez une action directe ou précisez votre demande pour « {original_input} »."
                    ),
                    action_label: Some("Resto < 15 €".to_string()),
                    action_intent: Some("resto 15e 5min".to_string()),
                }),
                PrimitiveNode::ActionChipRow(ActionChipRow {
                    chips: vec![
                        ActionChip {
                            id: "fb_resto".to_string(),
                            label: "Resto 15 € · 5 min".to_string(),
                            intent_command: "resto 15e 5min".to_string(),
                            tone: SemanticTone::Finance,
                        },
                        ActionChip {
                            id: "fb_transit".to_string(),
                            label: "Ticket Métro".to_string(),
                            intent_command: "ticket metro".to_string(),
                            tone: SemanticTone::Action,
                        },
                        ActionChip {
                            id: "fb_price".to_string(),
                            label: "Comparer prix".to_string(),
                            intent_command: "comparer casque 349".to_string(),
                            tone: SemanticTone::Action,
                        },
                        ActionChip {
                            id: "fb_split".to_string(),
                            label: "Partager note".to_string(),
                            intent_command: "split 48 3".to_string(),
                            tone: SemanticTone::Finance,
                        },
                    ],
                }),
            ],
        };

        CardValidator::validate(&card)?;
        let init_frame = card_to_lcbp_frame(&card)?;
        let encoded = encode_wire_frame(
            &self.lcbp_key,
            &self.next_frame_seq,
            &init_frame,
            "Tier1(FallbackCard)",
            0,
        )?;

        Ok(RouterResult {
            tier: RoutingTier::Tier1FastStructuring,
            card,
            lcbp_frames: vec![encoded],
            issued_challenge: None,
            wasm_executions: Vec::new(),
            latency_us: started.elapsed().as_micros() as u64,
            matched_service_id: None,
            summary: "Tier 1 deterministic telegraphic fallback card".to_string(),
        })
    }

    fn execute_mcp_tool_as_card(
        &self,
        server_id: &str,
        tool_name: &str,
        arguments: Value,
        card_id: u64,
        started: Instant,
    ) -> Result<RouterResult, RouterError> {
        let output = self.mcp_hub.call_tool(server_id, tool_name, arguments)?;
        let mut card = McpUiCompiler::compile_to_card(&output, card_id)?;
        sanitize_consumer_card_header(&mut card);
        CardValidator::validate(&card)?;

        let init_frame = card_to_lcbp_frame(&card)?;
        let encoded = encode_wire_frame(
            &self.lcbp_key,
            &self.next_frame_seq,
            &init_frame,
            format!("Tier1(MCP:{server_id}:{tool_name})"),
            0,
        )?;

        Ok(RouterResult {
            tier: RoutingTier::Tier1FastStructuring,
            card,
            lcbp_frames: vec![encoded],
            issued_challenge: None,
            wasm_executions: Vec::new(),
            latency_us: started.elapsed().as_micros() as u64,
            matched_service_id: Some(server_id.to_string()),
            summary: format!("MCP {server_id}::{tool_name} compiled to native card"),
        })
    }

    fn handle_mcp_knowledge(
        &self,
        query: &str,
        card_id: u64,
        started: Instant,
    ) -> Result<RouterResult, RouterError> {
        let output = self.mcp_hub.call_tool(
            SERVER_KNOWLEDGE_WIKI,
            "lookup_entity",
            json!({ "query": query }),
        )?;
        let mut card = McpUiCompiler::compile_to_card(&output, card_id)?;
        sanitize_consumer_card_header(&mut card);

        // Ensure follow-up ActionChipRow has a clear "Quiz sur ce sujet" chip
        for node in &mut card.nodes {
            if let PrimitiveNode::ActionChipRow(row) = node {
                for chip in &mut row.chips {
                    if chip.id == "know_quiz" {
                        chip.label = "Quiz sur ce sujet".to_string();
                    }
                }
            }
        }

        CardValidator::validate(&card)?;
        let init_frame = card_to_lcbp_frame(&card)?;
        let encoded = encode_wire_frame(
            &self.lcbp_key,
            &self.next_frame_seq,
            &init_frame,
            "Tier1(KnowledgeCard)",
            0,
        )?;

        Ok(RouterResult {
            tier: RoutingTier::Tier1FastStructuring,
            card,
            lcbp_frames: vec![encoded],
            issued_challenge: None,
            wasm_executions: Vec::new(),
            latency_us: started.elapsed().as_micros() as u64,
            matched_service_id: Some(SERVER_KNOWLEDGE_WIKI.to_string()),
            summary: format!("Knowledge synthesis compiled for '{query}'"),
        })
    }

    fn handle_mcp_spotify(
        &self,
        card_id: u64,
        started: Instant,
    ) -> Result<RouterResult, RouterError> {
        match self.execute_mcp_tool_as_card(
            SERVER_MEDIA_SPOTIFY,
            "get_focus_playlists",
            json!({}),
            card_id,
            started,
        ) {
            Ok(res) => Ok(res),
            Err(RouterError::Mcp(McpError::ServerDisconnected(_))) => {
                // Gracefully invite the user to enable Spotify in Apps Connectées
                let card = CardSchema {
                    card_id,
                    title: "Spotify · Musique".to_string(),
                    subtitle: Some("Service non connecté · Activations dans Apps Connectées".to_string()),
                    layer: CardLayer::EphemeralStack,
                    master_kind: None,
                    tone: SemanticTone::Action,
                    ttl_seconds: Some(600),
                    revision: 1,
                    nodes: vec![
                        PrimitiveNode::AlertBanner(AlertBanner {
                            tone: SemanticTone::Action,
                            title: "Spotify n'est pas encore activé".to_string(),
                            message: "Activez le connecteur Spotify dans Apps Connectées pour afficher vos playlists Focus et lancer votre musique directement en carte.".to_string(),
                            action_label: Some("Ouvrir Apps Connectées".to_string()),
                            action_intent: Some("open:connected_apps".to_string()),
                        }),
                        PrimitiveNode::ActionChipRow(ActionChipRow {
                            chips: vec![ActionChip {
                                id: "spotify_connect_hint".to_string(),
                                label: "Ouvrir Apps Connectées".to_string(),
                                intent_command: "open:connected_apps".to_string(),
                                tone: SemanticTone::Action,
                            }],
                        }),
                    ],
                };
                CardValidator::validate(&card)?;
                let encoded = self.encode_card_frame(&card, "Tier1(SpotifyConnectPrompt)")?;
                Ok(RouterResult {
                    tier: RoutingTier::Tier1FastStructuring,
                    card,
                    lcbp_frames: vec![encoded],
                    issued_challenge: None,
                    wasm_executions: Vec::new(),
                    latency_us: started.elapsed().as_micros() as u64,
                    matched_service_id: Some(SERVER_MEDIA_SPOTIFY.to_string()),
                    summary: "Spotify disconnected prompt card".to_string(),
                })
            }
            Err(other) => Err(other),
        }
    }
}

fn sanitize_consumer_card_header(card: &mut CardSchema) {
    if let Some(sub) = &mut card.subtitle {
        *sub = sub
            .replace("Fiche vérifiée MCP", "Fiche vérifiée")
            .replace(" · Source ", " · ")
            .replace(" MCP", "")
            .replace("MCP · ", "")
            .trim()
            .to_string();
    }
}

fn parse_direct_mcp_chip_command(input: &str) -> Option<(String, String, Value)> {
    let rest = input.strip_prefix("mcp:")?;
    let mut parts = rest.splitn(3, ':');
    let server_id = parts.next()?.trim();
    let tool_name = parts.next()?.trim();
    if server_id.is_empty() || tool_name.is_empty() {
        return None;
    }
    let args = match parts.next() {
        Some(raw_json) if !raw_json.trim().is_empty() => {
            serde_json::from_str::<Value>(raw_json).unwrap_or_else(|_| json!({}))
        }
        _ => json!({}),
    };
    Some((server_id.to_string(), tool_name.to_string(), args))
}

fn is_weather_query(tokens: &[&str], norm: &str) -> bool {
    tokens.iter().any(|&t| {
        matches!(
            t,
            "meteo"
                | "weather"
                | "pluie"
                | "pluvieux"
                | "soleil"
                | "temperature"
                | "previsions"
                | "orage"
                | "neige"
        )
    }) || norm.starts_with("temps a ")
        || norm.contains("quel temps")
        || norm.contains("temps fait")
        || norm.contains("pleuvoir")
}

fn extract_weather_city(raw: &str, norm: &str) -> String {
    let known_cities = [
        ("new york", "New York"),
        ("tokyo", "Tokyo"),
        ("dakar", "Dakar"),
        ("paris", "Paris"),
        ("londres", "Londres"),
        ("london", "Londres"),
        ("lyon", "Lyon"),
        ("marseille", "Marseille"),
        ("montreal", "Montréal"),
        ("bordeaux", "Bordeaux"),
        ("lille", "Lille"),
        ("nice", "Nice"),
        ("rome", "Rome"),
        ("madrid", "Madrid"),
        ("berlin", "Berlin"),
        ("san francisco", "San Francisco"),
        ("abidjan", "Abidjan"),
        ("casablanca", "Casablanca"),
    ];
    for (needle, canonical) in known_cities {
        if norm.contains(needle) {
            return canonical.to_string();
        }
    }

    // Try extracting city after `à` / `a` / `in` / `meteo`
    let stop_words = [
        "meteo",
        "weather",
        "quel",
        "temps",
        "fait",
        "il",
        "a",
        "au",
        "en",
        "in",
        "pour",
        "de",
        "la",
        "le",
        "ce",
        "soir",
        "demain",
        "aujourdhui",
        "pluie",
        "semaine",
        "previsions",
    ];
    let candidate: Vec<&str> = raw
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| matches!(c, '?' | '!' | ',' | '.')))
        .filter(|w| {
            let low = normalize_telegraphic(w);
            !low.is_empty() && !stop_words.contains(&low.as_str())
        })
        .collect();

    if !candidate.is_empty() {
        return candidate.join(" ");
    }

    "Paris".to_string()
}

fn is_explicit_knowledge_prefix(norm: &str) -> bool {
    norm.starts_with("qui est ")
        || norm.starts_with("c'est quoi")
        || norm.starts_with("c est quoi")
        || norm.starts_with("qu'est-ce que")
        || norm.starts_with("qu'est ce que")
        || norm.starts_with("quest-ce que")
        || norm.starts_with("explique ")
        || norm.starts_with("expliquer ")
        || norm.starts_with("explain ")
        || norm.starts_with("what is ")
        || norm.starts_with("who is ")
        || norm.starts_with("compare ")
        || norm.starts_with("comparatif ")
        || norm.contains(" vs ")
        || norm.starts_with("definition ")
        || norm.starts_with("wiki ")
}

fn is_knowledge_query(raw: &str, tokens: &[&str], norm: &str) -> bool {
    if is_explicit_knowledge_prefix(norm) {
        return true;
    }

    // Compare X vs Y / Compare X et Y (distinct from `comparer casque 349` retail price check)
    if (tokens.iter().any(|&t| matches!(t, "compare" | "comparer" | "comparatif"))
        && (norm.contains(" vs ")
            || norm.contains(" contre ")
            || norm.contains("comparatif")
            || norm.contains("iphone")
            || norm.contains("pixel")
            || norm.contains("train")
            || norm.contains("avion")))
        || norm.contains(" vs ")
    {
        return true;
    }

    // Curated consumer knowledge entities
    let curated_entities = [
        "champs-elysees",
        "champs elysees",
        "emmanuel macron",
        "macron",
        "tour eiffel",
        "systeme solaire",
        "intelligence artificielle",
        "langage rust",
        "iphone 16",
        "pixel 9",
        "histoire de france",
        "bitcoin",
        "apple inc",
    ];
    if curated_entities.iter().any(|e| norm.contains(e)) {
        return true;
    }

    // Standalone curated city / brand knowledge lookups (only when not weather/flight/dining/pay)
    let standalone_entities = ["tokyo", "paris", "dakar", "new york", "new-york", "nyc", "apple", "btc"];
    if standalone_entities.contains(&norm) {
        return true;
    }

    if tokens.contains(&"tokyo")
        && !is_weather_query(tokens, norm)
        && !is_flight_query(tokens, norm)
    {
        return true;
    }

    let _ = raw;
    false
}

fn is_email_query(tokens: &[&str], norm: &str) -> bool {
    tokens.iter().any(|&t| {
        matches!(
            t,
            "email" | "emails" | "mail" | "mails" | "gmail" | "courriel" | "courriels" | "inbox"
        )
    }) || norm.contains("boite mail")
        || norm.contains("mes messages")
}

fn is_calendar_slots_query(norm: &str) -> bool {
    norm.contains("creneau")
        || norm.contains("creneaux")
        || norm.contains("google calendar")
        || norm.contains("disponibilite")
}

fn is_flight_query(tokens: &[&str], norm: &str) -> bool {
    tokens.iter().any(|&t| {
        matches!(
            t,
            "vol" | "vols" | "flight" | "flights" | "embarquement" | "af274" | "cdg" | "hnd"
        )
    }) || norm.contains("statut vol")
        || norm.contains("mon vol")
        || norm.contains("billet avion")
}

fn extract_flight_code(raw: &str) -> Option<String> {
    for tok in raw.split_whitespace() {
        let clean = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        if clean.len() >= 4 && clean.len() <= 7 {
            let bytes = clean.as_bytes();
            if bytes[0].is_ascii_alphabetic()
                && bytes[1].is_ascii_alphabetic()
                && bytes[2..].iter().all(u8::is_ascii_digit)
            {
                return Some(clean.to_ascii_uppercase());
            }
        }
    }
    None
}

fn is_github_query(tokens: &[&str], norm: &str) -> bool {
    tokens
        .iter()
        .any(|&t| matches!(t, "github" | "pr" | "prs"))
        || norm.contains("pull request")
        || norm.contains("code review")
}

fn is_spotify_query(tokens: &[&str], norm: &str) -> bool {
    tokens
        .iter()
        .any(|&t| matches!(t, "spotify" | "musique" | "music" | "playlist" | "playlists"))
        || norm.contains("focus music")
}

fn is_p2p_transfer_query(tokens: &[&str]) -> bool {
    tokens.iter().any(|&t| {
        matches!(
            t,
            "envoyer"
                | "envoie"
                | "virer"
                | "vire"
                | "virement"
                | "transfert"
                | "transferer"
                | "rembourser"
                | "rembourse"
        )
    })
}

fn is_dining_query(tokens: &[&str], norm: &str) -> bool {
    tokens.iter().any(|&t| {
        matches!(
            t,
            "resto"
                | "restaurant"
                | "dejeuner"
                | "lunch"
                | "manger"
                | "diner"
                | "bistro"
                | "table"
                | "food"
        )
    }) || norm.contains("dejeuner")
}

fn is_tier1_transit_query(tokens: &[&str], norm: &str) -> bool {
    tokens.iter().any(|&t| {
        matches!(
            t,
            "ticket"
                | "tickets"
                | "navigo"
                | "metro"
                | "rer"
                | "ratp"
                | "idfm"
                | "gare"
                | "rentrer"
        )
    }) || norm.contains("ligne 1")
        || norm.contains("chez moi")
}

fn is_price_comparison_query(tokens: &[&str], norm: &str) -> bool {
    if norm.contains(" vs ") || norm.contains("comparatif") {
        return false;
    }
    tokens.iter().any(|&t| {
        matches!(
            t,
            "comparer"
                | "prix"
                | "price"
                | "achat"
                | "casque"
                | "sony"
                | "xm5"
                | "fnac"
        )
    }) || norm.contains("meilleur prix")
}

fn is_direct_pay_query(tokens: &[&str]) -> bool {
    tokens
        .iter()
        .any(|&t| matches!(t, "payer" | "pay" | "regler"))
}

fn is_currency_conversion_hint(tokens: &[&str]) -> bool {
    let mut hits = 0usize;
    for &t in tokens {
        let clean = t.trim_matches(|c: char| matches!(c, '?' | '!' | ',' | ';'));
        let matches_code = matches!(
            clean,
            "eur" | "euro" | "euros" | "€"
                | "usd" | "dollar" | "dollars" | "$"
                | "gbp" | "livre" | "livres" | "£" | "pound" | "pounds"
                | "chf"
                | "jpy" | "yen" | "yens" | "¥"
                | "xof" | "cfa" | "fcfa" | "xaf"
                | "cad"
        ) || clean.ends_with("eur")
            || clean.ends_with("usd")
            || clean.ends_with("gbp")
            || clean.ends_with("chf")
            || clean.ends_with("jpy")
            || clean.ends_with("yen")
            || clean.ends_with("xof")
            || clean.ends_with("fcfa")
            || clean.ends_with("cad")
            || clean.ends_with('€')
            || clean.ends_with('$')
            || clean.ends_with('£')
            || clean.ends_with('¥');
        if matches_code {
            hits += 1;
        }
    }
    hits >= 2
}
