//! Core runtime engine for Liquid Cards OS.
//!
//! Provides:
//! - [`memory_store`]: SQLite Encrypted Personal Memory Graph (`ContextCipher` ChaCha20-Poly1305 + HKDF-SHA256)
//! - [`state`]: Reactive 3-Layer OS State Machine (`MasterDeckState` + `EphemeralStackState`)
//! - [`reflex`]: Tier 0 On-Device Reflex Classifier (< 20 ms, 100% offline) & Direct Voice Mutation Engine
//! - [`uniffi_api`]: UniFFI-compatible native client handle ([`LiquidCoreHandle`])

pub mod calculator;
pub mod error;
pub mod memory_store;
pub mod quiz;
pub mod reflex;
pub mod state;
pub mod uniffi_api;

pub use calculator::{
    evaluate_expression, format_fr_number, try_evaluate_calculator,
    try_evaluate_calculator_with_rates,
};
pub use error::CoreError;
#[cfg(feature = "sqlite")]
pub use memory_store::{EncryptedMemoryRow, EncryptedMemoryStore};
pub use memory_store::{
    default_demo_contacts, default_demo_places, default_demo_receipts, record_types,
    MemoryContact, MemoryGraphSnapshot, MemoryReceipt, SavedPlace, UserPreferences, DEMO_USER_ID,
};
pub use quiz::try_generate_quiz;
pub use reflex::{
    classify_offline_intent, classify_offline_intent_with_deck, extract_numeric_tokens,
    extract_time_hhmm, format_minor_currency, mutate_card_voice, normalize_telegraphic,
    ReflexClassification, ReflexIntentKind,
};
pub use state::{
    master_card_ids, ArchivedCardEvent, EphemeralStackState, ExecutionDeckState, LiquidOsState,
    LivingTimelineState, MasterDeckState, NearbyMerchantSummary, SpatialRadarState, TransitLineEta,
};
pub use uniffi_api::{decode_lcbp_wire_hex, DecodedLcbpEnvelope, LiquidCoreHandle};

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use lcbp_protocol::encode_frame;
    use liquid_crypto::{verify_payment_signature, PaymentChallengePayload};
    use liquid_primitives::{
        card_to_lcbp_frame, CardValidator, FilteredList, FilteredListItem, PrimitiveNode,
        SubscriptionStatus, TimelineEventStatus,
    };

    use super::*;

    #[cfg(feature = "sqlite")]
    #[test]
    fn encrypted_memory_store_roundtrip_seed_and_zero_plaintext_at_rest() {
        let store = EncryptedMemoryStore::in_memory([0xA5; 32]).unwrap();
        let snap = store.seed_demo_user().unwrap();

        assert_eq!(snap.user_id, "usr_demo");
        assert_eq!(snap.preferences.dietary, vec!["végétarien", "sans-arachides"]);
        assert_eq!(snap.preferences.lunch_budget_minor, 1_800);
        assert_eq!(snap.preferences.monthly_budget_minor, 150_000);
        assert_eq!(snap.preferences.currency, "EUR");
        assert_eq!(snap.preferences.home_address, "14 Rue de Turenne, Paris 4e");
        assert_eq!(snap.preferences.work_address, "Station F, Paris 13e");
        assert_eq!(
            snap.preferences.frequent_contacts,
            vec!["Camille", "Léo", "Sofia", "Youssef"]
        );
        assert_eq!(snap.places.len(), 3);
        assert_eq!(snap.contacts.len(), 4);
        assert_eq!(snap.receipts.len(), 2);
        assert_eq!(snap.encrypted_record_count, 10);

        // Verify zero plaintext leaks in stored SQLite ciphertexts.
        let raw_rows = store.raw_encrypted_rows("usr_demo").unwrap();
        assert_eq!(raw_rows.len(), 10);
        for row in &raw_rows {
            let ct = row.blob.ciphertext_hex.to_lowercase();
            assert!(!ct.contains(&hex::encode("Turenne")));
            assert!(!ct.contains(&hex::encode("Camille")));
            assert!(!ct.contains(&hex::encode("Station F")));
        }

        // Cross-user isolation: another user cannot decrypt usr_demo records.
        assert!(store.get_preferences("usr_attacker").unwrap().is_none());
    }

    #[test]
    fn reactive_state_machine_master_deck_and_ephemeral_lifecycle() {
        let mut os = LiquidOsState::demo_default();

        // All 3 stateful Master Deck cards validate strictly.
        for card in os.master_deck.to_cards() {
            CardValidator::validate(&card).unwrap();
        }

        // Living Timeline: notify contact + shift +15m + add event.
        let notice = os
            .master_deck
            .living_timeline
            .notify_contact("evt_tgv_lyon")
            .unwrap();
        assert!(notice.contains("TGV 6625"));
        let shifted = os
            .master_deck
            .living_timeline
            .shift_event_15m("evt_tgv_lyon")
            .unwrap();
        assert_eq!(shifted.time_label, "18:15");
        assert_eq!(shifted.transit_margin_min, Some(21));
        assert_eq!(shifted.status, TimelineEventStatus::Upcoming);

        let added = os.master_deck.living_timeline.add_event(
            "Keynote Design & IA",
            "19:30",
            Some("Palais de Tokyo".to_string()),
            Some(15),
        );
        assert_eq!(added.title, "Keynote Design & IA");
        assert_eq!(os.master_deck.living_timeline.events.len(), 5);

        // Execution Deck: 4 realistic projects + toggle completion.
        assert_eq!(os.master_deck.execution_deck.projects.len(), 4);
        let toggled = os
            .master_deck
            .execution_deck
            .toggle_project_completed("proj_passeport")
            .unwrap();
        assert!(toggled.completed);
        assert_eq!(toggled.progress_pct, 100);

        // Ephemeral Stack: push -> voice patch -> dismiss -> archive.
        let split_cls =
            classify_offline_intent("split 48 3", &os.preferences, None, None, 9001).unwrap();
        os.ephemeral_stack.push_card(split_cls.card.clone()).unwrap();
        assert_eq!(os.ephemeral_stack.active_cards().len(), 1);

        let patch = mutate_card_voice(&split_cls.card, "ajoute 1 personne").unwrap();
        let patched = os.ephemeral_stack.apply_patch(&patch).unwrap();
        assert_eq!(patched.revision, 2);

        let archived = os
            .ephemeral_stack
            .dismiss_card(9001, "user_swipe_dismiss")
            .unwrap();
        assert_eq!(archived.card_id, 9001);
        assert!(os.ephemeral_stack.active_cards().is_empty());
        assert_eq!(os.ephemeral_stack.archived_events().len(), 1);
    }

    #[test]
    fn tier0_reflex_classifies_all_families_under_20ms() {
        let prefs = UserPreferences::demo_default();
        let timeline = LivingTimelineState::demo_default();

        let cases = [
            ("split 48 3", ReflexIntentKind::BillSplit),
            ("partage 64.50 4", ReflexIntentKind::BillSplit),
            ("abo netflix stop", ReflexIntentKind::SubscriptionControl),
            ("plafonne spotify 10", ReflexIntentKind::SubscriptionControl),
            ("gare lyon 18h", ReflexIntentKind::ScheduleTransit),
            ("agenda demain", ReflexIntentKind::ScheduleTransit),
            ("budget", ReflexIntentKind::BudgetPulse),
            ("solde", ReflexIntentKind::BudgetPulse),
        ];

        for (idx, (cmd, expected_intent)) in cases.iter().enumerate() {
            let started = Instant::now();
            let result = classify_offline_intent(
                cmd,
                &prefs,
                Some(&timeline),
                Some(128_440),
                7000 + idx as u64,
            )
            .unwrap_or_else(|| panic!("expected Tier 0 match for '{cmd}'"));
            let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;

            assert_eq!(result.intent, *expected_intent, "command: {cmd}");
            assert!(result.offline_capable);
            assert!(
                elapsed_ms < 20.0,
                "Tier 0 reflex exceeded 20ms latency budget for '{cmd}': {elapsed_ms:.3}ms"
            );
            CardValidator::validate(&result.card).unwrap();
        }

        // Verify cent-exact split conservation on non-divisible amount (64.50 / 4 = 1613, 1613, 1612, 1612).
        let split = classify_offline_intent("partage 64.50 4", &prefs, None, None, 7100).unwrap();
        let alloc = split
            .card
            .nodes
            .iter()
            .find_map(|n| match n {
                PrimitiveNode::SplitAllocator(a) => Some(a),
                _ => None,
            })
            .unwrap();
        assert_eq!(alloc.total_minor, 6_450);
        assert_eq!(alloc.participants.len(), 4);
        assert_eq!(alloc.participants[1].name, "Camille");
        assert_eq!(alloc.participants[2].name, "Léo");
        assert_eq!(alloc.participants[3].name, "Sofia");
        alloc.validate_exact_sum().unwrap();
    }

    #[test]
    fn direct_voice_mutation_engine_patches_all_four_targets() {
        let prefs = UserPreferences::demo_default();

        // 1. "plutôt demain matin" patches TimeSlotPicker
        let sched = classify_offline_intent("gare lyon 18h", &prefs, None, None, 8001).unwrap();
        let p1 = mutate_card_voice(&sched.card, "plutôt demain matin").unwrap();
        let mut c1 = sched.card.clone();
        c1.apply_patch(&p1).unwrap();
        let picker = c1
            .nodes
            .iter()
            .find_map(|n| match n {
                PrimitiveNode::TimeSlotPicker(t) => Some(t),
                _ => None,
            })
            .unwrap();
        assert_eq!(picker.date_label, "Demain matin");
        assert_eq!(picker.slots[0].time_label, "08:30");

        // 2. "plafonne à 20 euros" patches SubscriptionGuard
        let sub = classify_offline_intent("abo netflix stop", &prefs, None, None, 8002).unwrap();
        let p2 = mutate_card_voice(&sub.card, "plafonne à 20 euros").unwrap();
        let mut c2 = sub.card.clone();
        c2.apply_patch(&p2).unwrap();
        let guard = c2
            .nodes
            .iter()
            .find_map(|n| match n {
                PrimitiveNode::SubscriptionGuard(g) => Some(g),
                _ => None,
            })
            .unwrap();
        assert_eq!(guard.status, SubscriptionStatus::Capped { limit_minor: 2_000 });

        // 3. "ajoute 1 personne" & "en 4 parts" rebalances SplitAllocator with exact cent sum
        let split = classify_offline_intent("split 45 3", &prefs, None, None, 8003).unwrap();
        let p3 = mutate_card_voice(&split.card, "ajoute 1 personne").unwrap();
        let mut c3 = split.card.clone();
        c3.apply_patch(&p3).unwrap();
        let alloc = c3
            .nodes
            .iter()
            .find_map(|n| match n {
                PrimitiveNode::SplitAllocator(a) => Some(a),
                _ => None,
            })
            .unwrap();
        assert_eq!(alloc.participants.len(), 4);
        alloc.validate_exact_sum().unwrap();
        assert_eq!(alloc.participants.iter().map(|p| p.share_minor).sum::<i64>(), 4_500);

        // 4. "sans gluten" filters FilteredList & updates AlertBanner
        let mut menu_card = sched.card.clone();
        menu_card.nodes = vec![PrimitiveNode::FilteredList(FilteredList {
            heading: "Menu Déjeuner".to_string(),
            filter_tags: vec!["végétarien".to_string()],
            items: vec![
                FilteredListItem {
                    id: "i1".to_string(),
                    title: "Bol Soba Sarrasin".to_string(),
                    subtitle: None,
                    price_label: Some("15,00 €".to_string()),
                    tags: vec!["végétarien".to_string(), "sans-gluten".to_string()],
                    compatible: true,
                },
                FilteredListItem {
                    id: "i2".to_string(),
                    title: "Pita Chou-Fleur".to_string(),
                    subtitle: None,
                    price_label: Some("14,00 €".to_string()),
                    tags: vec!["végétarien".to_string()],
                    compatible: true,
                },
            ],
        })];
        let p4 = mutate_card_voice(&menu_card, "sans gluten").unwrap();
        menu_card.apply_patch(&p4).unwrap();
        let list = menu_card
            .nodes
            .iter()
            .find_map(|n| match n {
                PrimitiveNode::FilteredList(l) => Some(l),
                _ => None,
            })
            .unwrap();
        assert!(list.items[0].compatible);
        assert!(!list.items[1].compatible);
    }

    #[test]
    fn uniffi_handle_decodes_lcbp_and_signs_challenges() {
        let handle = LiquidCoreHandle::new_demo().unwrap();
        let cls_json = handle
            .classify_offline_intent_json("split 48 3")
            .unwrap()
            .expect("should match Tier 0");
        let cls: ReflexClassification = serde_json::from_str(&cls_json).unwrap();

        // Encode card into real LCBP v0.1 binary frame and decode via handle.
        let key = [0x33u8; 32];
        let lcbp_frame = card_to_lcbp_frame(&cls.card).unwrap();
        let wire = encode_frame(&key, 7, &lcbp_frame).unwrap();
        let decoded_json = handle
            .decode_lcbp_frame_json(&hex::encode(key), 7, &hex::encode(wire))
            .unwrap();
        let decoded: DecodedLcbpEnvelope = serde_json::from_str(&decoded_json).unwrap();
        assert_eq!(
            decoded,
            DecodedLcbpEnvelope::CardInit {
                card_id: cls.card.card_id,
                card: cls.card,
            }
        );

        // Sign a TX_CHALLENGE payload and verify with Ed25519 pubkey.
        let payload = PaymentChallengePayload {
            challenge_id: "chg_uniffi_01".to_string(),
            amount_minor: 4_860,
            currency: "EUR".to_string(),
            merchant_id: "mrc_bistro_arts".to_string(),
            nonce_hex: "00112233445566778899aabbccddeeff".to_string(),
            expires_at_epoch: 1_900_000_000,
        };
        let sig_hex = handle
            .sign_tx_challenge_hex(&serde_json::to_string(&payload).unwrap())
            .unwrap();
        assert!(verify_payment_signature(&handle.device_public_key_hex(), &payload, &sig_hex).is_ok());
    }

    #[test]
    fn consumer_intents_daily_briefing_and_quick_agenda_add_with_zero_dev_jargon() {
        let prefs = UserPreferences::demo_default();
        let timeline = LivingTimelineState::demo_default();
        let mut deck = ExecutionDeckState::demo_default();

        // Verify all seeded goals are authentic consumer goals with zero dev jargon.
        let forbidden = ["chacha20", "lcbp", "wasmtime", "lsm", "kill-switch", "vectoriel"];
        for project in &deck.projects {
            let text = format!("{} {}", project.title, project.next_action).to_lowercase();
            for term in forbidden {
                assert!(
                    !text.contains(term),
                    "dev jargon '{term}' leaked into seeded project: {text}"
                );
            }
        }

        // Test adding a new consumer project
        let added_proj = deck
            .add_project(
                "Appartement Marais",
                "Perso",
                "Envoyer le dossier locatif complet",
                Some("Mardi".to_string()),
            )
            .unwrap();
        assert_eq!(added_proj.title, "Appartement Marais");
        assert_eq!(deck.projects.len(), 5);

        // 1. Bilan du Jour (`ma journée`, `bilan`, `résumé`, `aujourd'hui`)
        for cmd in ["ma journée", "bilan", "résumé", "aujourd'hui"] {
            let res = classify_offline_intent_with_deck(
                cmd,
                &prefs,
                Some(&timeline),
                Some(&deck),
                Some(128_440),
                9100,
            )
            .unwrap_or_else(|| panic!("expected DailyBriefing for '{cmd}'"));
            assert_eq!(res.intent, ReflexIntentKind::DailyBriefing);
            CardValidator::validate(&res.card).unwrap();
            assert!(res
                .card
                .nodes
                .iter()
                .any(|n| matches!(n, PrimitiveNode::HeaderStat(_))));
            assert!(res
                .card
                .nodes
                .iter()
                .any(|n| matches!(n, PrimitiveNode::TimelineStream(_))));
            assert!(res
                .card
                .nodes
                .iter()
                .any(|n| matches!(n, PrimitiveNode::ProjectMicroAction(_))));
            assert!(res
                .card
                .nodes
                .iter()
                .any(|n| matches!(n, PrimitiveNode::ActionChipRow(_))));
        }

        // 2. Ajout Rapide Agenda (`rdv ...`, `dentiste 16h30`, `dîner léo 20h`)
        for (cmd, expected_time, expected_title_substr) in [
            ("dentiste 16h30", "16:30", "Dentiste"),
            ("dîner léo 20h", "20:00", "Dîner Léo"),
            ("rdv banque 14h15", "14:15", "Banque"),
        ] {
            let res = classify_offline_intent_with_deck(
                cmd,
                &prefs,
                Some(&timeline),
                Some(&deck),
                None,
                9200,
            )
            .unwrap_or_else(|| panic!("expected QuickAgendaAdd for '{cmd}'"));
            assert_eq!(res.intent, ReflexIntentKind::QuickAgendaAdd);
            CardValidator::validate(&res.card).unwrap();
            assert!(res
                .card
                .nodes
                .iter()
                .any(|n| matches!(n, PrimitiveNode::HeaderStat(_))));
            assert!(res
                .card
                .nodes
                .iter()
                .any(|n| matches!(n, PrimitiveNode::TimeSlotPicker(_))));
            let has_add_chip = res.card.nodes.iter().any(|n| match n {
                PrimitiveNode::ActionChipRow(row) => row.chips.iter().any(|c| {
                    c.intent_command.starts_with("timeline:add:")
                        && c.intent_command.contains(expected_time)
                        && c.intent_command.contains(expected_title_substr)
                }),
                _ => false,
            });
            assert!(has_add_chip, "expected timeline:add chip for '{cmd}'");
        }
    }

    #[test]
    fn calculator_engine_handles_arithmetic_currency_loan_vat_and_units() {
        let prefs = UserPreferences::demo_default();

        // Arithmetic expressions
        let arith1 = classify_offline_intent("(1250 * 1.2) / 3", &prefs, None, None, 9301).unwrap();
        assert_eq!(arith1.intent, ReflexIntentKind::Calculator);
        CardValidator::validate(&arith1.card).unwrap();
        let calc1 = arith1.card.nodes.iter().find_map(|n| match n {
            PrimitiveNode::CalculatorCard(c) => Some(c),
            _ => None,
        }).unwrap();
        assert_eq!(calc1.result_display, "500");

        let arith2 = classify_offline_intent("480 + 195 * 2", &prefs, None, None, 9302).unwrap();
        let calc2 = arith2.card.nodes.iter().find_map(|n| match n {
            PrimitiveNode::CalculatorCard(c) => Some(c),
            _ => None,
        }).unwrap();
        assert_eq!(calc2.result_display, "870");

        let pct = classify_offline_intent("18% de 2400", &prefs, None, None, 9303).unwrap();
        let calc_pct = pct.card.nodes.iter().find_map(|n| match n {
            PrimitiveNode::CalculatorCard(c) => Some(c),
            _ => None,
        }).unwrap();
        assert_eq!(calc_pct.result_display, "432,00");
        assert_eq!(calc_pct.sliders.len(), 2);

        // Currency conversion with interactive slider
        for cmd in [
            "25000 yen en eur",
            "150 usd en eur",
            "500 eur en usd",
            "100000 xof en eur",
        ] {
            let cur = classify_offline_intent(cmd, &prefs, None, None, 9304)
                .unwrap_or_else(|| panic!("expected currency calc for '{cmd}'"));
            assert_eq!(cur.intent, ReflexIntentKind::Calculator);
            CardValidator::validate(&cur.card).unwrap();
            let c = cur.card.nodes.iter().find_map(|n| match n {
                PrimitiveNode::CalculatorCard(c) => Some(c),
                _ => None,
            }).unwrap();
            assert_eq!(c.mode, "currency");
            assert_eq!(c.sliders.len(), 1);
        }

        // Loan simulator with 3 sliders + exact amortization (~1 449,90 € / mois for 250k / 20y / 3.5%)
        let loan = classify_offline_intent("crédit 250000 sur 20 ans à 3.5%", &prefs, None, None, 9305).unwrap();
        CardValidator::validate(&loan.card).unwrap();
        let c_loan = loan.card.nodes.iter().find_map(|n| match n {
            PrimitiveNode::CalculatorCard(c) => Some(c),
            _ => None,
        }).unwrap();
        assert_eq!(c_loan.mode, "loan");
        assert_eq!(c_loan.sliders.len(), 3);
        assert!(c_loan.result_display.contains("1 449"));

        // VAT/TVA & Unit conversions
        for cmd in ["tva 480", "ttc 1000", "12 km en miles", "75 kg en lbs"] {
            let res = classify_offline_intent(cmd, &prefs, None, None, 9306)
                .unwrap_or_else(|| panic!("expected calculator for '{cmd}'"));
            assert_eq!(res.intent, ReflexIntentKind::Calculator);
            CardValidator::validate(&res.card).unwrap();
        }
    }

    #[test]
    fn quiz_and_guided_choice_engine_generates_valid_quiz_cards() {
        let prefs = UserPreferences::demo_default();

        for cmd in [
            "quiz",
            "quiz culture",
            "quiz histoire",
            "quiz géographie",
            "quiz tech",
            "quiz:Les Champs-Élysées",
        ] {
            let res = classify_offline_intent(cmd, &prefs, None, None, 9401)
                .unwrap_or_else(|| panic!("expected quiz for '{cmd}'"));
            assert_eq!(res.intent, ReflexIntentKind::Quiz);
            CardValidator::validate(&res.card).unwrap();
            let q = res.card.nodes.iter().find_map(|n| match n {
                PrimitiveNode::QuizCard(q) => Some(q),
                _ => None,
            }).unwrap();
            assert_eq!(q.mode, "quiz");
            assert_eq!(q.questions.len(), 4);
            for question in &q.questions {
                assert_eq!(question.options.len(), 4);
                assert!(question.correct_option_id.is_some());
                assert!(!question.explanation.is_empty());
            }
        }

        for cmd in [
            "aide-moi choisir",
            "choisir un cadeau",
            "planifier mon week-end",
        ] {
            let res = classify_offline_intent(cmd, &prefs, None, None, 9402)
                .unwrap_or_else(|| panic!("expected guided_choice for '{cmd}'"));
            assert_eq!(res.intent, ReflexIntentKind::Quiz);
            CardValidator::validate(&res.card).unwrap();
            let q = res.card.nodes.iter().find_map(|n| match n {
                PrimitiveNode::QuizCard(q) => Some(q),
                _ => None,
            }).unwrap();
            assert_eq!(q.mode, "guided_choice");
            assert!(q.questions.len() >= 3);
            for question in &q.questions {
                assert!(question.options.len() >= 3);
                assert!(question.correct_option_id.is_none());
            }
        }
    }

    #[test]
    fn uniffi_facade_and_udl_schema_match_all_methods() {
        let seed_hex = hex::encode([0x11u8; 32]);
        let mem_hex = hex::encode([0x22u8; 32]);
        let handle = LiquidCoreHandle::with_seed_hex(&seed_hex, &mem_hex).unwrap();

        let master_json = handle.get_master_deck_json().unwrap();
        let master_cards: Vec<liquid_primitives::CardSchema> =
            serde_json::from_str(&master_json).unwrap();
        assert_eq!(master_cards.len(), 3);

        // Calculator + Quiz + Telegraphic input push cards onto Ephemeral Stack.
        let calc_json = handle
            .evaluate_calculator("15% de 240")
            .unwrap()
            .expect("calculator card");
        let calc_card: liquid_primitives::CardSchema = serde_json::from_str(&calc_json).unwrap();
        CardValidator::validate(&calc_card).unwrap();

        let quiz_json = handle
            .generate_quiz("quiz histoire")
            .unwrap()
            .expect("quiz card");
        let quiz_card: liquid_primitives::CardSchema = serde_json::from_str(&quiz_json).unwrap();
        CardValidator::validate(&quiz_card).unwrap();

        let split_json = handle
            .process_telegraphic_input("split 60 3")
            .unwrap()
            .expect("split classification");
        let split_cls: ReflexClassification = serde_json::from_str(&split_json).unwrap();
        let mutated_json = handle
            .mutate_active_card_voice(split_cls.card.card_id, "ajoute 1 personne")
            .unwrap()
            .expect("mutated card");
        let mutated_card: liquid_primitives::CardSchema =
            serde_json::from_str(&mutated_json).unwrap();
        assert_eq!(mutated_card.revision, 2);

        let stack_json = handle.get_ephemeral_stack_json().unwrap();
        let stack_cards: Vec<liquid_primitives::CardSchema> =
            serde_json::from_str(&stack_json).unwrap();
        assert_eq!(stack_cards.len(), 3);

        // Verify decode_lcbp_frame and sign_tx_challenge canonical UniFFI aliases.
        let key = [0x44u8; 32];
        let lcbp_frame = card_to_lcbp_frame(&calc_card).unwrap();
        let wire = encode_frame(&key, 12, &lcbp_frame).unwrap();
        let decoded = handle
            .decode_lcbp_frame(&hex::encode(key), 12, &hex::encode(wire))
            .unwrap();
        assert!(decoded.contains("\"kind\":\"card_init\""));

        let payload = PaymentChallengePayload {
            challenge_id: "chg_udl_01".to_string(),
            amount_minor: 1_990,
            currency: "EUR".to_string(),
            merchant_id: "mrc_cafe".to_string(),
            nonce_hex: "00112233445566778899aabbccddeeff".to_string(),
            expires_at_epoch: 1_900_000_000,
        };
        let sig_hex = handle
            .sign_tx_challenge(&serde_json::to_string(&payload).unwrap())
            .unwrap();
        assert!(verify_payment_signature(&handle.device_public_key_hex(), &payload, &sig_hex).is_ok());

        // Verify liquid_core.udl schema file declares all required UniFFI symbols.
        let udl = include_str!("liquid_core.udl");
        for symbol in [
            "namespace liquid_core",
            "interface LiquidCoreHandle",
            "process_telegraphic_input",
            "mutate_active_card_voice",
            "decode_lcbp_frame",
            "sign_tx_challenge",
            "get_master_deck_json",
            "get_ephemeral_stack_json",
            "evaluate_calculator",
            "generate_quiz",
        ] {
            assert!(udl.contains(symbol), "liquid_core.udl missing '{symbol}'");
        }
    }

    #[test]
    fn v05_safe_expression_evaluator_tip_calculator_and_live_fx_rates() {
        // Safe arithmetic, powers, functions, percentages
        assert!((evaluate_expression("2^10").unwrap() - 1024.0).abs() < 1e-9);
        assert!((evaluate_expression("2^3^2").unwrap() - 512.0).abs() < 1e-9);
        assert!((evaluate_expression("sqrt(144) + abs(-8) * 2").unwrap() - 28.0).abs() < 1e-9);
        assert!((evaluate_expression("round(3.6) + floor(2.9) + ceil(1.1)").unwrap() - 8.0).abs() < 1e-9);
        assert!((evaluate_expression("250 * 20%").unwrap() - 50.0).abs() < 1e-9);

        // Safety rejections: div-by-zero, negative sqrt, excessive nesting, unknown identifier
        assert!(evaluate_expression("10 / 0").is_err());
        assert!(evaluate_expression("sqrt(-9)").is_err());
        assert!(evaluate_expression("evil(12)").is_err());
        let deep_parens = format!("{}1{}", "(".repeat(100), ")".repeat(100));
        assert!(evaluate_expression(&deep_parens).is_err());

        // Tip / Pourboire calculator (solo & split across guests)
        let (tip_card, rule) = try_evaluate_calculator("pourboire 15% sur 80€ à 4 personnes", 9501)
            .expect("tip card");
        assert_eq!(rule, "calculator_tip");
        CardValidator::validate(&tip_card).unwrap();
        let calc = tip_card
            .nodes
            .iter()
            .find_map(|n| match n {
                PrimitiveNode::CalculatorCard(c) => Some(c),
                _ => None,
            })
            .unwrap();
        assert_eq!(calc.mode, "tip");
        assert_eq!(calc.result_display, "23,00 €"); // (80 * 1.15) / 4 = 23.00
        assert_eq!(calc.sliders.len(), 3);

        // Live FX rate injection overrides reference rate cleanly
        let live_rates = vec![
            ("EUR".to_string(), 1.0),
            ("USD".to_string(), 1.12),
            ("XOF".to_string(), 655.957),
        ];
        let (fx_card, fx_rule) =
            try_evaluate_calculator_with_rates("100 eur en usd", 9502, Some(&live_rates))
                .expect("fx card");
        assert_eq!(fx_rule, "calculator_currency");
        CardValidator::validate(&fx_card).unwrap();
        let fx_calc = fx_card
            .nodes
            .iter()
            .find_map(|n| match n {
                PrimitiveNode::CalculatorCard(c) => Some(c),
                _ => None,
            })
            .unwrap();
        assert_eq!(fx_calc.result_display, "112,00 $");
        assert!(fx_card.subtitle.unwrap_or_default().contains("BCE"));
    }
}
