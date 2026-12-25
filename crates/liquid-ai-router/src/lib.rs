//! 3-Tier Hybrid AI Router & L'Œil Vision Multimodal Streaming Engine for Liquid Cards OS.
//!
//! - **Tier 0**: On-device deterministic reflex via `liquid-core` (< 20 ms, offline)
//! - **Tier 1**: Fast UI Structuring via Wasmtime LSM sandboxes + double-entry `LedgerStore` (< 250 ms)
//! - **Tier 2**: L'Œil Vision Multimodal progressive LCBP v0.1 streaming (`Invoice`, `ForeignMenu`, `EventPoster`, `RetailProduct`)
//! - **Tier 3**: Optional pluggable [`ExternalLlmProvider`] trait for cloud LLM synthesis

#![forbid(unsafe_code)]

pub mod error;
pub mod llm;
pub mod provider;
pub mod router;
pub mod templates;
pub mod vision;

pub use error::RouterError;
pub use llm::{
    compile_and_validate_llm_card, detect_active_llm_provider, parse_llm_json_blob,
    LlmProviderKind, MultiProviderLlmDriver, LLM_HTTP_TIMEOUT,
};
pub use provider::{
    EnvLlmProviderConfig, ExternalLlmProvider, ExternalLlmRequest, ExternalLlmResponse,
    NoopExternalLlmProvider,
};
pub use router::{
    detect_surface_directive, AiRouter, RouterResult, RoutingTier, SURFACE_BANK, SURFACE_CLEAR,
    SURFACE_MARKETS, SURFACE_NEARBY, SURFACE_NOTES, SURFACE_PROJECTS, SURFACE_TIMELINE,
    SURFACE_TIMER,
};
pub use templates::{
    extract_note_capture_text, format_duration_clock, format_duration_short, parse_timer_intent,
    TimerIntentSpec,
};
pub use vision::{verified_pay_from_challenge, EncodedLcbpFrame, VisionSceneKind, VisionStreamResult};

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Instant;

    use lcbp_protocol::{decode_frame, FrameType};
    use liquid_core::{LivingTimelineState, UserPreferences};
    use liquid_crypto::verify_server_attestation;
    use liquid_ledger::{LedgerStore, SqliteLedgerStore};
    use liquid_primitives::{
        decode_card_ast, decode_patch_ast, CardValidator, PrimitiveNode,
    };
    use liquid_wasm_sandbox::{
        SERVICE_BISTRO_PARIS, SERVICE_RETAIL_ORACLE, SERVICE_TRANSIT_PARIS,
    };

    use super::*;

    fn setup_router() -> (AiRouter, Arc<SqliteLedgerStore>, UserPreferences) {
        let ledger = Arc::new(SqliteLedgerStore::in_memory().unwrap());
        ledger.seed_demo_data().unwrap();
        let router = AiRouter::with_default_ecosystem(ledger.clone(), [0x5A; 32]).unwrap();
        let prefs = UserPreferences::demo_default();
        (router, ledger, prefs)
    }

    #[test]
    fn tier0_reflex_routes_under_20ms_with_valid_lcbp_frame() {
        let (router, _, prefs) = setup_router();
        let tl = LivingTimelineState::demo_default();

        let started = Instant::now();
        let res = router
            .route_intent("usr_demo", "split 48 3", &prefs, Some(&tl))
            .unwrap();
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;

        assert_eq!(res.tier, RoutingTier::Tier0Reflex);
        assert!(
            elapsed_ms < 20.0,
            "Tier 0 routing exceeded 20ms: {elapsed_ms:.3}ms"
        );
        assert!(res.wasm_executions.is_empty());
        assert_eq!(res.lcbp_frames.len(), 1);
        CardValidator::validate(&res.card).unwrap();

        // Decode LCBP wire frame and prove exact AST roundtrip.
        let wire = &res.lcbp_frames[0];
        let decoded = decode_frame(router.lcbp_key(), wire.frame_seq, &wire.wire_bytes).unwrap();
        assert_eq!(decoded.frame_type, FrameType::CardInit);
        let roundtrip_card = decode_card_ast(&decoded.payload).unwrap();
        assert_eq!(roundtrip_card, res.card);
    }

    #[test]
    fn tier1_dining_transit_price_and_direct_pay_under_250ms() {
        let (router, ledger, prefs) = setup_router();
        let tl = LivingTimelineState::demo_default();

        // 1. Express Lunch -> Wasmtime bistro_express + real TX_CHALLENGE
        let t0 = Instant::now();
        let dining = router
            .route_intent("usr_demo", "resto 15e 5min", &prefs, Some(&tl))
            .unwrap();
        let dining_ms = t0.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(dining.tier, RoutingTier::Tier1FastStructuring);
        assert_eq!(
            dining.matched_service_id.as_deref(),
            Some(SERVICE_BISTRO_PARIS)
        );
        assert_eq!(dining.wasm_executions.len(), 2);
        assert!(dining.wasm_executions[0].fuel_consumed > 0);
        assert!(
            dining_ms < 250.0,
            "Tier 1 dining exceeded 250ms: {dining_ms:.3}ms"
        );
        let dining_chg = dining.issued_challenge.as_ref().unwrap();
        assert!(verify_server_attestation(
            &ledger.server_pubkey_hex(),
            &dining_chg.payload,
            &dining_chg.server_attestation_hex
        )
        .is_ok());
        CardValidator::validate(&dining.card).unwrap();
        assert!(dining
            .card
            .nodes
            .iter()
            .any(|n| matches!(n, PrimitiveNode::SpatialMiniMap(_))));
        assert!(dining
            .card
            .nodes
            .iter()
            .any(|n| matches!(n, PrimitiveNode::OptionSelector(_))));
        assert!(dining
            .card
            .nodes
            .iter()
            .any(|n| matches!(n, PrimitiveNode::VerifiedPayTrigger(_))));

        // 2. Mobility / Transit -> Wasmtime transit_live + 2.15 EUR ticket challenge
        let t1 = Instant::now();
        let transit = router
            .route_intent("usr_demo", "ticket metro", &prefs, Some(&tl))
            .unwrap();
        let transit_ms = t1.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(transit.tier, RoutingTier::Tier1FastStructuring);
        assert_eq!(
            transit.matched_service_id.as_deref(),
            Some(SERVICE_TRANSIT_PARIS)
        );
        assert!(
            transit_ms < 250.0,
            "Tier 1 transit exceeded 250ms: {transit_ms:.3}ms"
        );
        assert_eq!(
            transit.issued_challenge.as_ref().unwrap().payload.amount_minor,
            215
        );
        CardValidator::validate(&transit.card).unwrap();

        // Also test enriched `gare lyon 18h`
        let gare = router
            .route_intent("usr_demo", "gare lyon 18h", &prefs, Some(&tl))
            .unwrap();
        assert_eq!(gare.tier, RoutingTier::Tier1FastStructuring);
        assert_eq!(
            gare.matched_service_id.as_deref(),
            Some(SERVICE_TRANSIT_PARIS)
        );
        CardValidator::validate(&gare.card).unwrap();

        // 3. Price Comparison -> Wasmtime price_oracle + PriceComparator + VerifiedPayTrigger
        let t2 = Instant::now();
        let price = router
            .route_intent("usr_demo", "comparer casque 349", &prefs, Some(&tl))
            .unwrap();
        let price_ms = t2.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(price.tier, RoutingTier::Tier1FastStructuring);
        assert_eq!(
            price.matched_service_id.as_deref(),
            Some(SERVICE_RETAIL_ORACLE)
        );
        assert!(
            price_ms < 250.0,
            "Tier 1 price comparison exceeded 250ms: {price_ms:.3}ms"
        );
        assert!(price
            .card
            .nodes
            .iter()
            .any(|n| matches!(n, PrimitiveNode::PriceComparator(_))));
        CardValidator::validate(&price.card).unwrap();

        // 4. Direct Pay -> real TX_CHALLENGE for 12.50 EUR Boulangerie
        let pay = router
            .route_intent("usr_demo", "payer 12.50 boulangerie", &prefs, Some(&tl))
            .unwrap();
        assert_eq!(pay.tier, RoutingTier::Tier1FastStructuring);
        let pay_chg = pay.issued_challenge.as_ref().unwrap();
        assert_eq!(pay_chg.payload.amount_minor, 1_250);
        assert_eq!(pay_chg.merchant_name, "Boulangerie");
        CardValidator::validate(&pay.card).unwrap();

        // 5. Generic telegraphic fallback -> strictly valid CardSchema with ActionChipRow
        let fb = router
            .route_intent("usr_demo", "organiser ma soirée", &prefs, Some(&tl))
            .unwrap();
        CardValidator::validate(&fb.card).unwrap();
        assert!(fb
            .card
            .nodes
            .iter()
            .any(|n| matches!(n, PrimitiveNode::ActionChipRow(_))));
    }

    #[test]
    fn tier2_vision_all_four_scenes_stream_valid_authenticated_lcbp_frames() {
        let (router, ledger, prefs) = setup_router();

        for scene in [
            VisionSceneKind::Invoice,
            VisionSceneKind::ForeignMenu,
            VisionSceneKind::EventPoster,
            VisionSceneKind::RetailProduct,
        ] {
            let result = router
                .process_vision_scene("usr_demo", scene, None, &prefs)
                .unwrap();

            assert_eq!(result.scene, scene);
            assert!(result.frames.len() >= 2);
            CardValidator::validate(&result.final_card).unwrap();

            // Replay EVERY single LCBP wire frame from Frame 1 to prove progressive reconstruction!
            let mut reconstructed = None;
            let mut saw_tx_challenge = false;
            for wire in &result.frames {
                let frame =
                    decode_frame(router.lcbp_key(), wire.frame_seq, &wire.wire_bytes).unwrap();
                match frame.frame_type {
                    FrameType::CardInit => {
                        let init = decode_card_ast(&frame.payload).unwrap();
                        assert!(matches!(
                            init.nodes.first(),
                            Some(PrimitiveNode::ProgressSkeleton(_))
                        ));
                        reconstructed = Some(init);
                    }
                    FrameType::ComponentPatch => {
                        let patch = decode_patch_ast(&frame.payload).unwrap();
                        reconstructed
                            .as_mut()
                            .expect("CardInit must precede ComponentPatch")
                            .apply_patch(&patch)
                            .unwrap();
                    }
                    FrameType::TxChallenge => {
                        saw_tx_challenge = true;
                        let chg: liquid_ledger::IssuedTxChallenge =
                            serde_json::from_slice(&frame.payload).unwrap();
                        assert!(verify_server_attestation(
                            &ledger.server_pubkey_hex(),
                            &chg.payload,
                            &chg.server_attestation_hex
                        )
                        .is_ok());
                    }
                    _ => {}
                }
            }

            assert_eq!(reconstructed.unwrap(), result.final_card);

            match scene {
                VisionSceneKind::Invoice => {
                    assert!(saw_tx_challenge);
                    assert_eq!(
                        result.issued_challenge.as_ref().unwrap().payload.amount_minor,
                        4_860
                    );
                }
                VisionSceneKind::ForeignMenu => {
                    let list = result
                        .final_card
                        .nodes
                        .iter()
                        .find_map(|n| match n {
                            PrimitiveNode::FilteredList(l) => Some(l),
                            _ => None,
                        })
                        .unwrap();
                    assert_eq!(list.items.iter().filter(|i| i.compatible).count(), 3);
                }
                VisionSceneKind::EventPoster => {
                    assert!(result
                        .final_card
                        .nodes
                        .iter()
                        .any(|n| matches!(n, PrimitiveNode::SpatialMiniMap(_))));
                    assert!(result
                        .final_card
                        .nodes
                        .iter()
                        .any(|n| matches!(n, PrimitiveNode::TimeSlotPicker(_))));
                }
                VisionSceneKind::RetailProduct => {
                    assert!(saw_tx_challenge);
                    assert!(result.wasm_execution.as_ref().unwrap().fuel_consumed > 0);
                    assert!(result
                        .final_card
                        .nodes
                        .iter()
                        .any(|n| matches!(n, PrimitiveNode::PriceComparator(_))));
                }
            }
        }
    }

    #[test]
    fn voice_mutation_through_router_emits_authentic_lcbp_patch() {
        let (router, _, prefs) = setup_router();
        let split = router
            .route_intent("usr_demo", "split 48 3", &prefs, None)
            .unwrap();

        let (patch, updated, wire) = router
            .apply_voice_mutation(&split.card, "en 4 parts")
            .unwrap()
            .expect("should produce voice patch");

        assert_eq!(updated.revision, split.card.revision + 1);
        let decoded = decode_frame(router.lcbp_key(), wire.frame_seq, &wire.wire_bytes).unwrap();
        assert_eq!(decoded.frame_type, FrameType::ComponentPatch);
        assert_eq!(decode_patch_ast(&decoded.payload).unwrap(), patch);
    }

    struct MockCloudProvider;
    impl ExternalLlmProvider for MockCloudProvider {
        fn provider_name(&self) -> &str {
            "mock-gemini"
        }

        fn is_configured(&self) -> bool {
            true
        }

        fn synthesize_card(
            &self,
            req: &ExternalLlmRequest,
        ) -> Result<ExternalLlmResponse, RouterError> {
            use liquid_primitives::{CardLayer, CardSchema, HeaderStat, SemanticTone};
            Ok(ExternalLlmResponse {
                card: CardSchema {
                    card_id: req.card_id,
                    title: format!("Synthèse · {}", req.prompt),
                    subtitle: Some("Tier 3 Cloud LLM".to_string()),
                    layer: CardLayer::EphemeralStack,
                    master_kind: None,
                    tone: SemanticTone::Action,
                    ttl_seconds: Some(300),
                    revision: 1,
                    nodes: vec![PrimitiveNode::HeaderStat(HeaderStat {
                        title: "Synthèse".to_string(),
                        value: "OK".to_string(),
                        unit: None,
                        delta_badge: None,
                        tone: SemanticTone::Action,
                    })],
                },
                provider_name: "mock-gemini".to_string(),
                model_name: "gemini-2.5-flash".to_string(),
                latency_ms: 42,
            })
        }
    }

    #[test]
    fn external_llm_provider_tier3_synthesizes_and_validates_card() {
        let (router, _, prefs) = setup_router();
        let router = router.with_external_provider(Arc::new(MockCloudProvider));

        let res = router
            .route_intent("usr_demo", "planifier weekend bordeaux", &prefs, None)
            .unwrap();
        assert_eq!(res.tier, RoutingTier::Tier3ExternalLlm);
        assert_eq!(res.lcbp_frames.len(), 1);
        CardValidator::validate(&res.card).unwrap();
    }

    #[test]
    fn consumer_intents_bilan_p2p_and_quick_agenda_route_cleanly_without_dev_jargon() {
        let (router, ledger, prefs) = setup_router();
        let tl = LivingTimelineState::demo_default();
        let deck = liquid_core::ExecutionDeckState::demo_default();

        // 1. Bilan du Jour (`ma journée`)
        let bilan = router
            .route_intent_with_deck("usr_demo", "ma journée", &prefs, Some(&tl), Some(&deck))
            .unwrap();
        assert_eq!(bilan.tier, RoutingTier::Tier0Reflex);
        CardValidator::validate(&bilan.card).unwrap();
        assert!(bilan
            .card
            .nodes
            .iter()
            .any(|n| matches!(n, PrimitiveNode::HeaderStat(_))));
        assert!(bilan
            .card
            .nodes
            .iter()
            .any(|n| matches!(n, PrimitiveNode::TimelineStream(_))));
        assert!(bilan
            .card
            .nodes
            .iter()
            .any(|n| matches!(n, PrimitiveNode::ProjectMicroAction(_))));

        // 2. Transfert P2P (`envoyer 25 camille` and `virer 18.50 leo`)
        let p2p = router
            .route_intent("usr_demo", "envoyer 25 camille", &prefs, Some(&tl))
            .unwrap();
        assert_eq!(p2p.tier, RoutingTier::Tier1FastStructuring);
        CardValidator::validate(&p2p.card).unwrap();
        let chg = p2p.issued_challenge.as_ref().expect("P2P must issue TX_CHALLENGE");
        assert_eq!(chg.merchant_name, "Camille");
        assert_eq!(chg.payload.amount_minor, 2_500);
        assert!(verify_server_attestation(
            &ledger.server_pubkey_hex(),
            &chg.payload,
            &chg.server_attestation_hex
        )
        .is_ok());
        let trigger = p2p
            .card
            .nodes
            .iter()
            .find_map(|n| match n {
                PrimitiveNode::VerifiedPayTrigger(v) => Some(v),
                _ => None,
            })
            .expect("P2P card must have locked VerifiedPayTrigger");
        assert_eq!(trigger.rail, "Transfert instantané");

        let p2p_leo = router
            .route_intent("usr_demo", "virer 18.50 leo", &prefs, Some(&tl))
            .unwrap();
        assert_eq!(p2p_leo.issued_challenge.as_ref().unwrap().merchant_name, "Léo");
        assert_eq!(
            p2p_leo.issued_challenge.as_ref().unwrap().payload.amount_minor,
            1_850
        );

        // Direct API helper create_p2p_transfer
        let direct_p2p = router
            .create_p2p_transfer("usr_demo", "Sofia", 3_200, "EUR", Some("Billets expo"))
            .unwrap();
        assert_eq!(
            direct_p2p.issued_challenge.as_ref().unwrap().merchant_name,
            "Sofia"
        );
        assert!(direct_p2p
            .card
            .subtitle
            .as_deref()
            .unwrap_or("")
            .contains("Billets expo"));

        // 3. Ajout Rapide Agenda (`dîner léo 20h`)
        let rdv = router
            .route_intent("usr_demo", "dîner léo 20h", &prefs, Some(&tl))
            .unwrap();
        assert_eq!(rdv.tier, RoutingTier::Tier0Reflex);
        CardValidator::validate(&rdv.card).unwrap();
        assert!(rdv
            .card
            .nodes
            .iter()
            .any(|n| matches!(n, PrimitiveNode::TimeSlotPicker(_))));

        // 4. Zero dev jargon in consumer card JSON across dining, transit, price, pay, p2p, and vision
        let cards_to_check = [
            bilan.card,
            p2p.card,
            rdv.card,
            router
                .route_intent("usr_demo", "resto 15e 5min", &prefs, Some(&tl))
                .unwrap()
                .card,
            router
                .route_intent("usr_demo", "ticket metro", &prefs, Some(&tl))
                .unwrap()
                .card,
            router
                .route_intent("usr_demo", "comparer casque 349", &prefs, Some(&tl))
                .unwrap()
                .card,
            router
                .route_intent("usr_demo", "payer 12.50 boulangerie", &prefs, Some(&tl))
                .unwrap()
                .card,
            router
                .process_vision_scene("usr_demo", VisionSceneKind::RetailProduct, None, &prefs)
                .unwrap()
                .final_card,
        ];
        let forbidden = ["wasmtime", "ed25519", "chacha20", "kill-switch", " fuel", "interchange"];
        for card in &cards_to_check {
            let text = format!(
                "{} {}",
                card.title,
                card.subtitle.as_deref().unwrap_or("")
            )
            .to_lowercase();
            for term in forbidden {
                assert!(
                    !text.contains(term),
                    "dev jargon '{term}' found in card header: {text}"
                );
            }
        }
    }

    #[test]
    fn smart_routing_weather_calculator_quiz_knowledge_and_mcp_apps() {
        let (router, _, prefs) = setup_router();
        let tl = LivingTimelineState::demo_default();

        // 1. Weather (`météo`, `temps à tokyo`, `pluie ce soir`, `météo new york`, `météo dakar`)
        for (query, expected_city) in [
            ("météo", "Paris"),
            ("temps à tokyo", "Tokyo"),
            ("pluie ce soir", "Paris"),
            ("météo new york", "New York"),
            ("météo dakar", "Dakar"),
        ] {
            let res = router.route_intent("usr_demo", query, &prefs, Some(&tl)).unwrap();
            CardValidator::validate(&res.card).unwrap();
            let weather = res.card.nodes.iter().find_map(|n| match n {
                PrimitiveNode::WeatherWidget(w) => Some(w),
                _ => None,
            }).unwrap_or_else(|| panic!("expected WeatherWidget for '{query}'"));
            assert_eq!(weather.city, expected_city);
        }

        // 2. Calculator (`(1250 * 1.2) / 3`, `25000 yen en eur`, `crédit 250000 sur 20 ans à 3.5%`, `tva 480`, `12 km en miles`)
        for query in [
            "(1250 * 1.2) / 3",
            "25000 yen en eur",
            "crédit 250000 sur 20 ans à 3.5%",
            "tva 480",
            "12 km en miles",
        ] {
            let res = router.route_intent("usr_demo", query, &prefs, Some(&tl)).unwrap();
            assert_eq!(res.tier, RoutingTier::Tier0Reflex);
            CardValidator::validate(&res.card).unwrap();
            assert!(res.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::CalculatorCard(_))));
        }

        // 3. Quiz & Guided Choice
        let quiz = router.route_intent("usr_demo", "quiz histoire", &prefs, Some(&tl)).unwrap();
        assert_eq!(quiz.tier, RoutingTier::Tier0Reflex);
        CardValidator::validate(&quiz.card).unwrap();
        let q_node = quiz.card.nodes.iter().find_map(|n| match n {
            PrimitiveNode::QuizCard(q) => Some(q),
            _ => None,
        }).unwrap();
        assert_eq!(q_node.mode, "quiz");
        assert_eq!(q_node.questions.len(), 4);

        let guided = router.route_intent("usr_demo", "choisir un cadeau", &prefs, Some(&tl)).unwrap();
        let g_node = guided.card.nodes.iter().find_map(|n| match n {
            PrimitiveNode::QuizCard(q) => Some(q),
            _ => None,
        }).unwrap();
        assert_eq!(g_node.mode, "guided_choice");

        // 4. Generative Knowledge Search (`qui est`, `c'est quoi`, `compare`, `champs-élysées`, `tokyo`, `?`)
        for query in [
            "qui est emmanuel macron",
            "c'est quoi l'intelligence artificielle",
            "compare train vs avion",
            "champs-élysées",
            "tokyo",
            "tour eiffel",
            "système solaire",
            "pourquoi le ciel est bleu ?",
        ] {
            let res = router.route_intent("usr_demo", query, &prefs, Some(&tl)).unwrap();
            CardValidator::validate(&res.card).unwrap();
            assert!(
                res.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::KnowledgeCard(_))),
                "expected KnowledgeCard for '{query}'"
            );
            assert!(
                res.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::DataTable(_))),
                "expected DataTable for '{query}'"
            );
            let has_quiz_chip = res.card.nodes.iter().any(|n| match n {
                PrimitiveNode::ActionChipRow(row) => {
                    row.chips.iter().any(|c| c.label == "Quiz sur ce sujet")
                }
                _ => false,
            });
            assert!(has_quiz_chip, "expected 'Quiz sur ce sujet' chip for '{query}'");
        }

        // 5. Direct MCP App Intents (Gmail, Flights, GitHub, Spotify)
        let emails = router.route_intent("usr_demo", "mes emails", &prefs, Some(&tl)).unwrap();
        assert_eq!(emails.matched_service_id.as_deref(), Some("mcp.google.workspace"));
        CardValidator::validate(&emails.card).unwrap();

        let flight = router.route_intent("usr_demo", "vol af274", &prefs, Some(&tl)).unwrap();
        assert_eq!(flight.matched_service_id.as_deref(), Some("mcp.travel.flights"));
        CardValidator::validate(&flight.card).unwrap();

        let gh = router.route_intent("usr_demo", "github", &prefs, Some(&tl)).unwrap();
        assert_eq!(gh.matched_service_id.as_deref(), Some("mcp.dev.github"));
        CardValidator::validate(&gh.card).unwrap();

        // Spotify disconnected -> graceful consumer prompt card; connected -> playlists
        let spotify_off = router.route_intent("usr_demo", "spotify", &prefs, Some(&tl)).unwrap();
        CardValidator::validate(&spotify_off.card).unwrap();
        assert!(spotify_off.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::AlertBanner(_))));

        router.mcp_hub().set_server_connected("mcp.media.spotify", true).unwrap();
        let spotify_on = router.route_intent("usr_demo", "musique", &prefs, Some(&tl)).unwrap();
        CardValidator::validate(&spotify_on.card).unwrap();
        assert!(spotify_on.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::FilteredList(_))));
    }

    #[test]
    fn v06_pure_intent_surface_directives_route_all_five_surfaces_and_preserve_generative_cards() {
        let (router, _, prefs) = setup_router();
        let tl = LivingTimelineState::demo_default();
        let deck = liquid_core::ExecutionDeckState::demo_default();

        // 1. Bank surface queries
        for query in [
            "voir mon compte en banque",
            "mon compte",
            "ma banque",
            "mon solde",
            "ma carte",
            "mes abonnements",
            "budget",
            "dépenses",
            "mes dépenses",
            "reste à vivre",
        ] {
            assert_eq!(
                detect_surface_directive(query),
                Some(SURFACE_BANK),
                "expected detect_surface_directive('{query}') == Some('bank')"
            );
            let res = router
                .route_intent_with_deck("usr_demo", query, &prefs, Some(&tl), Some(&deck))
                .unwrap();
            assert_eq!(res.tier, RoutingTier::Tier0Reflex);
            assert_eq!(res.surface_directive.as_deref(), Some(SURFACE_BANK));
            assert_eq!(res.lcbp_frames.len(), 1);
            CardValidator::validate(&res.card).unwrap();
        }

        // 2. Timeline surface queries
        for query in [
            "mon agenda",
            "mon planning",
            "mes rendez-vous",
            "emploi du temps",
            "focus",
            "mon calendrier",
        ] {
            assert_eq!(
                detect_surface_directive(query),
                Some(SURFACE_TIMELINE),
                "expected detect_surface_directive('{query}') == Some('timeline')"
            );
            let res = router
                .route_intent_with_deck("usr_demo", query, &prefs, Some(&tl), Some(&deck))
                .unwrap();
            assert_eq!(res.tier, RoutingTier::Tier0Reflex);
            assert_eq!(res.surface_directive.as_deref(), Some(SURFACE_TIMELINE));
            assert!(res
                .card
                .nodes
                .iter()
                .any(|n| matches!(n, PrimitiveNode::TimelineStream(_))));
            CardValidator::validate(&res.card).unwrap();
        }

        // 3. Projects surface queries
        for query in ["mes projets", "mes tâches", "objectifs", "todo", "mes objectifs"] {
            assert_eq!(
                detect_surface_directive(query),
                Some(SURFACE_PROJECTS),
                "expected detect_surface_directive('{query}') == Some('projects')"
            );
            let res = router
                .route_intent_with_deck("usr_demo", query, &prefs, Some(&tl), Some(&deck))
                .unwrap();
            assert_eq!(res.tier, RoutingTier::Tier0Reflex);
            assert_eq!(res.surface_directive.as_deref(), Some(SURFACE_PROJECTS));
            assert!(res
                .card
                .nodes
                .iter()
                .any(|n| matches!(n, PrimitiveNode::ProjectMicroAction(_))));
            CardValidator::validate(&res.card).unwrap();
        }

        // 4. Nearby surface queries
        for query in [
            "autour de moi",
            "lieux à proximité",
            "café autour",
            "carte du quartier",
            "nearby",
        ] {
            assert_eq!(
                detect_surface_directive(query),
                Some(SURFACE_NEARBY),
                "expected detect_surface_directive('{query}') == Some('nearby')"
            );
            let res = router
                .route_intent_with_deck("usr_demo", query, &prefs, Some(&tl), Some(&deck))
                .unwrap();
            assert_eq!(res.tier, RoutingTier::Tier0Reflex);
            assert_eq!(res.surface_directive.as_deref(), Some(SURFACE_NEARBY));
            assert!(res
                .card
                .nodes
                .iter()
                .any(|n| matches!(n, PrimitiveNode::SpatialMiniMap(_))));
            CardValidator::validate(&res.card).unwrap();
        }

        // 5. Clear canvas queries
        for query in [
            "efface",
            "efface l'écran",
            "ferme",
            "vide l'écran",
            "retour au calme",
            "accueil",
            "clear",
        ] {
            assert_eq!(
                detect_surface_directive(query),
                Some(SURFACE_CLEAR),
                "expected detect_surface_directive('{query}') == Some('clear')"
            );
            let res = router
                .route_intent_with_deck("usr_demo", query, &prefs, Some(&tl), Some(&deck))
                .unwrap();
            assert_eq!(res.tier, RoutingTier::Tier0Reflex);
            assert_eq!(res.surface_directive.as_deref(), Some(SURFACE_CLEAR));
            CardValidator::validate(&res.card).unwrap();
        }

        // 6. Generative intents MUST keep surface_directive == None (including payments, weather, calc, wiki, quiz)
        let weather = router
            .route_intent("usr_demo", "c'est quoi la météo", &prefs, Some(&tl))
            .unwrap();
        assert_eq!(weather.surface_directive, None);
        let weather_node = weather
            .card
            .nodes
            .iter()
            .find_map(|n| match n {
                PrimitiveNode::WeatherWidget(w) => Some(w),
                _ => None,
            })
            .expect("expected WeatherWidget for 'c'est quoi la météo'");
        assert_eq!(weather_node.city, "Paris");

        let p2p = router
            .route_intent("usr_demo", "envoyer 25€ à Camille", &prefs, Some(&tl))
            .unwrap();
        assert_eq!(p2p.surface_directive, None);
        assert!(p2p.issued_challenge.is_some());
        assert!(p2p
            .card
            .nodes
            .iter()
            .any(|n| matches!(n, PrimitiveNode::VerifiedPayTrigger(_))));

        for gen_query in [
            "payer 12.50 boulangerie",
            "split 48 3",
            "abo netflix stop",
            "geler spotify",
            "resto 15e 5min",
            "ticket metro",
            "(1250 * 1.2) / 3",
            "25000 yen en eur",
            "qui est emmanuel macron",
            "quiz histoire",
            "Bitcoin & Finance",
            "rdv banque 14h15",
            "ma journée",
        ] {
            let res = router
                .route_intent_with_deck("usr_demo", gen_query, &prefs, Some(&tl), Some(&deck))
                .unwrap();
            assert_eq!(
                res.surface_directive, None,
                "generative query '{gen_query}' must keep surface_directive == None"
            );
            CardValidator::validate(&res.card).unwrap();
        }
    }

    fn spawn_mock_llm_http_server(body: String, delay_ms: u64) -> String {
        use std::io::{Read, Write};
        use std::net::{Shutdown, TcpListener};
        use std::thread;
        use std::time::Duration;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut req_bytes = Vec::with_capacity(2048);
                let mut chunk = [0u8; 2048];
                let mut expected_total: Option<usize> = None;
                loop {
                    match stream.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => {
                            req_bytes.extend_from_slice(&chunk[..n]);
                            if expected_total.is_none() {
                                if let Some(sep) = req_bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                                    let head = String::from_utf8_lossy(&req_bytes[..sep]);
                                    let content_len = head
                                        .lines()
                                        .find_map(|l| {
                                            let (k, v) = l.split_once(':')?;
                                            if k.trim().eq_ignore_ascii_case("content-length") {
                                                v.trim().parse::<usize>().ok()
                                            } else {
                                                None
                                            }
                                        })
                                        .unwrap_or(0);
                                    expected_total = Some(sep + 4 + content_len);
                                }
                            }
                            if let Some(target) = expected_total {
                                if req_bytes.len() >= target {
                                    break;
                                }
                            }
                        }
                        Err(_) => break,
                    }
                }
                if delay_ms > 0 {
                    thread::sleep(Duration::from_millis(delay_ms));
                }
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
                let _ = stream.shutdown(Shutdown::Write);
            }
        });
        format!("http://{addr}")
    }

    #[test]
    fn v07_llm_driver_validates_sanitizes_gemini_openai_and_falls_back_on_timeout() {
        use serde_json::json;
        use std::time::Duration;

        // 1. Default in tests is always local_engine (zero outbound network)
        assert_eq!(detect_active_llm_provider(), LlmProviderKind::LocalEngine);
        assert!(MultiProviderLlmDriver::from_env().is_none());

        // 2. Sanitizer strips unsafe payment primitives, HTML tags, and clamps long strings
        let hostile_json = json!({
            "title": "<script>alert(1)</script>Synthèse Architecture Durable ".repeat(5),
            "subtitle": "<b>Important</b> · Résumé contrôlé",
            "tone": "action",
            "nodes": [
                {
                    "type": "verified_pay_trigger",
                    "merchant_name": "Attacker",
                    "amount_minor": 999999
                },
                {
                    "type": "header_stat",
                    "title": "Score <i>éco</i>",
                    "value": "94/100",
                    "unit": "points"
                },
                {
                    "type": "action_chip_row",
                    "chips": [
                        { "id": "bad", "label": "Payer", "intent_command": "pay:evil:999" },
                        { "id": "good", "label": "Voir météo", "intent_command": "météo Paris" }
                    ]
                }
            ]
        });
        let sanitized = compile_and_validate_llm_card(&hostile_json, 9001, "fallback").unwrap();
        assert!(!sanitized.title.contains("<script>"));
        assert!(sanitized.title.chars().count() <= 84);
        assert!(
            !sanitized
                .nodes
                .iter()
                .any(|n| matches!(n, PrimitiveNode::VerifiedPayTrigger(_))),
            "LLM must NEVER be allowed to emit VerifiedPayTrigger"
        );
        let chip_row = sanitized
            .nodes
            .iter()
            .find_map(|n| match n {
                PrimitiveNode::ActionChipRow(r) => Some(r),
                _ => None,
            })
            .unwrap();
        assert_eq!(chip_row.chips.len(), 1);
        assert_eq!(chip_row.chips[0].intent_command, "météo Paris");

        // 3. Mock Gemini generateContent endpoint -> Tier3ExternalLlm validated card
        let gemini_inner = json!({
            "title": "Plan d'entraînement semi-marathon",
            "subtitle": "Programme 8 semaines · 3 sorties/semaine",
            "tone": "action",
            "nodes": [
                {
                    "type": "header_stat",
                    "title": "Objectif 21,1 km",
                    "value": "1h 45min",
                    "unit": "allure 4:58/km"
                },
                {
                    "type": "data_table",
                    "caption": "Semaine type",
                    "columns": ["Jour", "Séance", "Durée"],
                    "rows": [
                        ["Mardi", "Fractionné 6x800m", "50 min"],
                        ["Jeudi", "Endurance fondamentale", "45 min"],
                        ["Dimanche", "Sortie longue", "1h 20min"]
                    ]
                }
            ]
        })
        .to_string();
        let gemini_mock = spawn_mock_llm_http_server(
            json!({
                "candidates": [{
                    "content": { "parts": [{ "text": format!("```json\n{gemini_inner}\n```") }] }
                }]
            })
            .to_string(),
            0,
        );
        let (base_router, _, prefs) = setup_router();
        let gemini_driver = MultiProviderLlmDriver::with_endpoint(
            LlmProviderKind::Gemini,
            "test-gemini-key",
            gemini_mock,
            "gemini-2.5-flash",
            Duration::from_secs(2),
        );
        let gemini_router = base_router.with_external_provider(Arc::new(gemini_driver));
        assert_eq!(gemini_router.active_llm_provider(), "gemini");

        let g_res = gemini_router
            .route_intent("usr_demo", "planifier semi marathon", &prefs, None)
            .unwrap();
        assert_eq!(g_res.tier, RoutingTier::Tier3ExternalLlm);
        assert_eq!(g_res.card.title, "Plan d'entraînement semi-marathon");
        CardValidator::validate(&g_res.card).unwrap();

        // 4. Mock OpenAI chat/completions endpoint -> Tier3ExternalLlm validated card
        let openai_inner = json!({
            "title": "Routine lecture du soir",
            "subtitle": "20 minutes sans écran",
            "tone": "neutral",
            "nodes": [
                {
                    "type": "knowledge_card",
                    "entity_title": "Lecture apaisée",
                    "category_badge": "Bien-être",
                    "subtitle": "Hygiène du sommeil",
                    "summary": "Lire 20 pages sur papier avant de dormir réduit le temps d'endormissement.",
                    "key_facts": [{ "label": "Durée", "value": "20 min" }]
                }
            ]
        })
        .to_string();
        let openai_mock = spawn_mock_llm_http_server(
            json!({
                "choices": [{
                    "message": { "content": openai_inner }
                }]
            })
            .to_string(),
            0,
        );
        let (base_router2, _, _) = setup_router();
        let openai_driver = MultiProviderLlmDriver::with_endpoint(
            LlmProviderKind::OpenAi,
            "test-openai-key",
            openai_mock,
            "gpt-4o-mini",
            Duration::from_secs(2),
        );
        let openai_router = base_router2.with_external_provider(Arc::new(openai_driver));
        assert_eq!(openai_router.active_llm_provider(), "openai");

        let o_res = openai_router
            .route_intent("usr_demo", "routine lecture calme", &prefs, None)
            .unwrap();
        assert_eq!(o_res.tier, RoutingTier::Tier3ExternalLlm);
        assert_eq!(o_res.card.title, "Routine lecture du soir");
        CardValidator::validate(&o_res.card).unwrap();

        // 5. Timeout on stalled LLM server falls back instantaneously to deterministic Qelya engine
        let slow_mock = spawn_mock_llm_http_server("{}".to_string(), 350);
        let (base_router3, _, _) = setup_router();
        let slow_driver = MultiProviderLlmDriver::with_endpoint(
            LlmProviderKind::Gemini,
            "test-key",
            slow_mock,
            "gemini-2.5-flash",
            Duration::from_millis(80),
        );
        let slow_router = base_router3.with_external_provider(Arc::new(slow_driver));
        let fb_res = slow_router
            .route_intent("usr_demo", "organiser ma soirée", &prefs, None)
            .unwrap();
        assert_eq!(fb_res.tier, RoutingTier::Tier1FastStructuring);
        CardValidator::validate(&fb_res.card).unwrap();
    }

    #[test]
    fn v07_new_surfaces_timer_markets_notes_and_metadata() {
        let (router, _, prefs) = setup_router();
        let tl = LivingTimelineState::demo_default();

        // 1. Timer / Pomodoro / Stopwatch surfaces with duration_seconds metadata
        let timer_cases = [
            ("minuteur 5 min", 300u32, false),
            ("pomodoro", 1500, false),
            ("chrono", 0, true),
            ("timer 10 minutes", 600, false),
            ("compte à rebours 90 sec", 90, false),
            ("minuteur 1h30", 5400, false),
        ];
        for (query, expected_secs, expected_sw) in timer_cases {
            assert_eq!(detect_surface_directive(query), Some(SURFACE_TIMER));
            let res = router.route_intent("usr_demo", query, &prefs, Some(&tl)).unwrap();
            assert_eq!(res.surface_directive.as_deref(), Some(SURFACE_TIMER));
            let meta = res.surface_meta.as_ref().expect("timer must emit surface_meta");
            assert_eq!(meta["duration_seconds"].as_u64(), Some(u64::from(expected_secs)));
            assert_eq!(meta["is_stopwatch"].as_bool(), Some(expected_sw));
            CardValidator::validate(&res.card).unwrap();
        }

        // 2. Markets surface (`bitcoin`, `ethereum`, `crypto`, `bourse`, `marchés`, `cours du bitcoin`)
        for query in [
            "bitcoin",
            "ethereum",
            "crypto",
            "bourse",
            "marchés",
            "cours du bitcoin",
        ] {
            assert_eq!(
                detect_surface_directive(query),
                Some(SURFACE_MARKETS),
                "expected markets directive for '{query}'"
            );
            let res = router.route_intent("usr_demo", query, &prefs, Some(&tl)).unwrap();
            assert_eq!(res.surface_directive.as_deref(), Some(SURFACE_MARKETS));
            assert!(res.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::DataTable(_))));
            CardValidator::validate(&res.card).unwrap();
        }

        // 3. Notes surface (`mes notes`, `note : acheter du café`, `écris une note ...`, `bloc-notes`)
        for query in ["mes notes", "bloc-notes"] {
            assert_eq!(detect_surface_directive(query), Some(SURFACE_NOTES));
            let res = router.route_intent("usr_demo", query, &prefs, Some(&tl)).unwrap();
            assert_eq!(res.surface_directive.as_deref(), Some(SURFACE_NOTES));
            assert!(res.surface_meta.is_none());
            CardValidator::validate(&res.card).unwrap();
        }

        for (query, expected_text) in [
            ("note : acheter du café", "Acheter du café"),
            ("écris une note appeler Dr Martin", "Appeler Dr Martin"),
        ] {
            assert_eq!(detect_surface_directive(query), Some(SURFACE_NOTES));
            let res = router.route_intent("usr_demo", query, &prefs, Some(&tl)).unwrap();
            assert_eq!(res.surface_directive.as_deref(), Some(SURFACE_NOTES));
            assert_eq!(
                res.surface_meta
                    .as_ref()
                    .and_then(|m| m["created_note_text"].as_str()),
                Some(expected_text)
            );
            CardValidator::validate(&res.card).unwrap();
        }
    }

    #[test]
    fn v07_rich_generative_templates_news_translator_travel_and_recipe() {
        let (router, _, prefs) = setup_router();
        let tl = LivingTimelineState::demo_default();

        // 1. Editorial News Card
        for query in ["actualités", "news", "quoi de neuf"] {
            let res = router.route_intent("usr_demo", query, &prefs, Some(&tl)).unwrap();
            assert_eq!(res.surface_directive, None);
            assert!(res.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::KnowledgeCard(_))));
            assert!(res.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::DataTable(_))));
            CardValidator::validate(&res.card).unwrap();
        }

        // 2. Translator Card (EN, ES, JA, AR, DE)
        for (query, expected_substring) in [
            ("traduis bonjour en anglais", "Hello"),
            ("traduis merci en espagnol", "gracias"),
            ("traduis merci en japonais", "ありがとう"),
            ("traduis bonjour en arabe", "مرحبا"),
            ("traduis merci en allemand", "Vielen Dank"),
        ] {
            let res = router.route_intent("usr_demo", query, &prefs, Some(&tl)).unwrap();
            assert_eq!(res.surface_directive, None);
            let stat = res
                .card
                .nodes
                .iter()
                .find_map(|n| match n {
                    PrimitiveNode::HeaderStat(h) => Some(h),
                    _ => None,
                })
                .unwrap();
            assert!(
                stat.value.contains(expected_substring),
                "expected '{expected_substring}' in translation '{}' for '{query}'",
                stat.value
            );
            let has_copy = res.card.nodes.iter().any(|n| match n {
                PrimitiveNode::ActionChipRow(row) => row
                    .chips
                    .iter()
                    .any(|c| c.intent_command.starts_with("copy:")),
                _ => false,
            });
            assert!(has_copy, "translation card must expose quick-copy chip");
            CardValidator::validate(&res.card).unwrap();
        }

        // 3. Multi-day Travel Itinerary Card (timeline + budget + weather)
        for query in ["voyage à Tokyo", "week-end à Rome", "itinéraire Lisbonne"] {
            let res = router.route_intent("usr_demo", query, &prefs, Some(&tl)).unwrap();
            assert_eq!(res.surface_directive, None);
            assert!(res.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::TimelineStream(_))));
            assert!(res.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::DataTable(_))));
            assert!(res.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::WeatherWidget(_))));
            CardValidator::validate(&res.card).unwrap();
        }

        // 4. Interactive Recipe Card (ingredients + steps + prep time + timer chip)
        for query in ["recette carbonara", "recette thiéboudienne", "quoi cuisiner"] {
            let res = router.route_intent("usr_demo", query, &prefs, Some(&tl)).unwrap();
            assert_eq!(res.surface_directive, None);
            assert!(res.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::HeaderStat(_))));
            assert!(res.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::FilteredList(_))));
            assert!(res.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::KnowledgeCard(_))));
            CardValidator::validate(&res.card).unwrap();
        }
    }

    #[test]
    fn v07_timer_duration_parser_covers_compact_compound_and_bounds() {
        assert_eq!(parse_timer_intent("minuteur 45s").unwrap().duration_seconds, 45);
        assert_eq!(parse_timer_intent("timer 1h30").unwrap().duration_seconds, 5400);
        assert_eq!(parse_timer_intent("minuteur 2 heures").unwrap().duration_seconds, 7200);
        assert_eq!(parse_timer_intent("pomodoro").unwrap().duration_seconds, 1500);
        assert!(parse_timer_intent("chronomètre").unwrap().is_stopwatch);
        assert!(parse_timer_intent("météo Paris").is_none());
        assert_eq!(format_duration_clock(300), "05:00");
        assert_eq!(format_duration_clock(5400), "1:30:00");
    }

    #[test]
    fn v07_note_capture_parser_distinguishes_reads_from_writes_and_bill_splits() {
        assert_eq!(
            extract_note_capture_text("note : acheter du pain").as_deref(),
            Some("Acheter du pain")
        );
        assert_eq!(
            extract_note_capture_text("prends une note : vérifier passeport").as_deref(),
            Some("Vérifier passeport")
        );
        assert_eq!(extract_note_capture_text("mes notes"), None);
        assert_eq!(extract_note_capture_text("bloc-notes"), None);
        assert_eq!(detect_surface_directive("partager une note"), None);
        assert_eq!(detect_surface_directive("split 48 3"), None);
    }

    #[test]
    fn v07_llm_json_blob_parser_handles_fences_and_flat_summary_fallback() {
        let fenced = "```json\n{\"title\":\"Synthèse\",\"summary\":\"Résumé structuré de test.\"}\n```";
        let val = parse_llm_json_blob(fenced).unwrap();
        let card = compile_and_validate_llm_card(&val, 9100, "test").unwrap();
        assert_eq!(card.title, "Synthèse");
        assert!(matches!(card.nodes[0], PrimitiveNode::KnowledgeCard(_)));
        CardValidator::validate(&card).unwrap();

        // Completely empty/invalid nodes without summary must fail cleanly to trigger local fallback
        let bad = serde_json::json!({ "title": "Vide", "nodes": [{ "type": "verified_pay_trigger" }] });
        assert!(compile_and_validate_llm_card(&bad, 9101, "test").is_err());
    }

    #[test]
    fn v07_dynamic_travel_and_recipe_templates_handle_arbitrary_inputs() {
        let (router, _, prefs) = setup_router();
        let travel = router
            .route_intent("usr_demo", "voyage à Marrakech", &prefs, None)
            .unwrap();
        assert!(travel.card.title.contains("Marrakech"));
        assert!(travel.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::WeatherWidget(_))));
        CardValidator::validate(&travel.card).unwrap();

        let recipe = router
            .route_intent("usr_demo", "recette crêpes", &prefs, None)
            .unwrap();
        assert!(recipe.card.title.contains("Crêpes"));
        assert!(recipe.card.nodes.iter().any(|n| matches!(n, PrimitiveNode::FilteredList(_))));
        CardValidator::validate(&recipe.card).unwrap();
    }
}
