//! 3-Tier Hybrid AI Router & L'Œil Vision Multimodal Streaming Engine for Liquid Cards OS.
//!
//! - **Tier 0**: On-device deterministic reflex via `liquid-core` (< 20 ms, offline)
//! - **Tier 1**: Fast UI Structuring via Wasmtime LSM sandboxes + double-entry `LedgerStore` (< 250 ms)
//! - **Tier 2**: L'Œil Vision Multimodal progressive LCBP v0.1 streaming (`Invoice`, `ForeignMenu`, `EventPoster`, `RetailProduct`)
//! - **Tier 3**: Optional pluggable [`ExternalLlmProvider`] trait for cloud LLM synthesis

pub mod error;
pub mod provider;
pub mod router;
pub mod vision;

pub use error::RouterError;
pub use provider::{
    EnvLlmProviderConfig, ExternalLlmProvider, ExternalLlmRequest, ExternalLlmResponse,
    NoopExternalLlmProvider,
};
pub use router::{
    detect_surface_directive, AiRouter, RouterResult, RoutingTier, SURFACE_BANK, SURFACE_CLEAR,
    SURFACE_NEARBY, SURFACE_PROJECTS, SURFACE_TIMELINE,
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
}
