use lcbp_protocol::{decode_frame, encode_frame, FrameType, LcbpStreamDecoder};
use liquid_primitives::{
    card_to_lcbp_frame, decode_card_ast, decode_patch_ast, encode_card_ast, encode_patch_ast,
    patch_to_lcbp_frame, ActionChip, ActionChipRow, AlertBanner, AstCodecError, CalcSlider,
    CalculatorCard, CardLayer, CardPatch, CardSchema, CardValidator, DailyWeather, DataTable,
    FilteredList, FilteredListItem, GeoPoint, HeaderStat, HourlyWeather, KeyFact, KnowledgeCard,
    KnowledgeSection, KnowledgeSource, MapMarker, MasterCardKind, OptionSelector, PatchOp,
    PermissionGateCard, PriceComparator, PriceHistoryPoint, PrimitiveNode, ProgressSkeleton,
    ProjectMicroAction, QrPayBadge, QuizCard, QuizOption, QuizQuestion, SelectableOption,
    SemanticTone, SpatialMiniMap, SplitAllocator, SplitParticipant, SubscriptionGuard,
    SubscriptionStatus, TimeSlot, TimeSlotPicker, TimelineEvent, TimelineEventStatus,
    TimelineStream, ValidationError, VerifiedPayTrigger, WeatherWidget, CANONICAL_PALETTE,
    DESIGN_TOKENS, MIN_VERIFIED_PAY_HOLD_MS, TOKEN_ACCENT_ACTION, TOKEN_ACCENT_ALERT,
    TOKEN_ACCENT_FINANCE, TOKEN_BG_CANVAS, TOKEN_BG_SURFACE, TOKEN_BORDER_SUBTLE,
    TOKEN_TEXT_PRIMARY, TOKEN_TEXT_SECONDARY,
};
use proptest::prelude::*;

fn sample_pay_trigger() -> VerifiedPayTrigger {
    VerifiedPayTrigger {
        challenge_id: "chg_01928374".into(),
        merchant_id: "mch_bistro_paris".into(),
        merchant_name: "Bistro Saint-Germain".into(),
        amount_minor: 4850,
        currency: "EUR".into(),
        nonce_hex: "9f86d081884c7d659a2feaa0c55ad015".into(),
        expires_at_epoch: 1_798_156_800,
        server_attestation_hex: "a3f1c9e0b47d62e8190abcdeff0123456789abcdef0123456789abcdef012345"
            .into(),
        hold_duration_ms: 850,
        rail: "virtual_card_nfc".into(),
    }
}

fn sample_option_selector() -> OptionSelector {
    OptionSelector {
        prompt: "Select train route to Lyon".into(),
        selected_id: Some("opt_tgv".into()),
        options: vec![
            SelectableOption {
                id: "opt_tgv".into(),
                title: "TGV InOui 6611".into(),
                subtitle: Some("Direct · Gare de Lyon".into()),
                badge: Some("Fastest".into()),
                metric: Some("1h 56m".into()),
                price_minor: Some(6900),
                currency: Some("EUR".into()),
            },
            SelectableOption {
                id: "opt_ouigo".into(),
                title: "OUIGO 7803".into(),
                subtitle: Some("Direct · Budget".into()),
                badge: Some("Best Value".into()),
                metric: Some("2h 04m".into()),
                price_minor: Some(2900),
                currency: Some("EUR".into()),
            },
        ],
    }
}

fn sample_split_allocator() -> SplitAllocator {
    let mut split = SplitAllocator {
        total_minor: 10_000,
        currency: "EUR".into(),
        participants: vec![
            SplitParticipant {
                id: "u1".into(),
                name: "Alice".into(),
                share_minor: 0,
                locked: false,
                paid: false,
            },
            SplitParticipant {
                id: "u2".into(),
                name: "Bob".into(),
                share_minor: 0,
                locked: false,
                paid: false,
            },
            SplitParticipant {
                id: "u3".into(),
                name: "Chloe".into(),
                share_minor: 0,
                locked: false,
                paid: false,
            },
        ],
    };
    split.rebalance_equal().unwrap();
    split
}

fn sample_all_15_primitives_card() -> CardSchema {
    CardSchema {
        card_id: 0x0001_0002_0003_0004,
        title: "Liquid OS Full Deck".into(),
        subtitle: Some("All 15 Atomic Pre-Verified Primitives".into()),
        layer: CardLayer::MasterDeck,
        master_kind: Some(MasterCardKind::VaultPay),
        tone: SemanticTone::Finance,
        ttl_seconds: Some(900),
        revision: 1,
        nodes: vec![
            // 0x01
            PrimitiveNode::HeaderStat(HeaderStat {
                title: "Safe-to-Spend".into(),
                value: "1,420.50".into(),
                unit: Some("EUR".into()),
                delta_badge: Some("+4.2%".into()),
                tone: SemanticTone::Finance,
            }),
            // 0x02
            PrimitiveNode::SpatialMiniMap(SpatialMiniMap {
                center_lat: 48.8566,
                center_lng: 2.3522,
                zoom: 14.5,
                route_polyline: vec![
                    GeoPoint {
                        lat: 48.8566,
                        lng: 2.3522,
                    },
                    GeoPoint {
                        lat: 48.8606,
                        lng: 2.3376,
                    },
                ],
                markers: vec![MapMarker {
                    id: "m1".into(),
                    label: "Cafe Flore".into(),
                    lat: 48.8540,
                    lng: 2.3325,
                    eta_min: Some(6),
                    price_label: Some("€4.50".into()),
                    highlight: true,
                }],
            }),
            // 0x03
            PrimitiveNode::OptionSelector(sample_option_selector()),
            // 0x04
            PrimitiveNode::SplitAllocator(sample_split_allocator()),
            // 0x05
            PrimitiveNode::TimeSlotPicker(TimeSlotPicker {
                date_label: "Fri Dec 25".into(),
                selected_slot_id: Some("slot_1400".into()),
                slots: vec![
                    TimeSlot {
                        id: "slot_1400".into(),
                        time_label: "14:00 - 14:45".into(),
                        margin_label: Some("+18m transit".into()),
                        conflict: false,
                        recommended: true,
                    },
                    TimeSlot {
                        id: "slot_1600".into(),
                        time_label: "16:00 - 16:45".into(),
                        margin_label: Some("-5m tight".into()),
                        conflict: true,
                        recommended: false,
                    },
                ],
            }),
            // 0x06
            PrimitiveNode::VerifiedPayTrigger(sample_pay_trigger()),
            // 0x07
            PrimitiveNode::SubscriptionGuard(SubscriptionGuard {
                subscription_id: "sub_cloud_pro".into(),
                merchant_name: "CloudCompute Pro".into(),
                category: "Infrastructure".into(),
                amount_minor: 2999,
                currency: "EUR".into(),
                renewal_date: "2027-01-01".into(),
                virtual_card_last4: "4821".into(),
                status: SubscriptionStatus::Capped { limit_minor: 3500 },
            }),
            // 0x08
            PrimitiveNode::TimelineStream(TimelineStream {
                current_time_label: "11:42".into(),
                delay_alert: Some("Metro Line 1 +7 min".into()),
                events: vec![TimelineEvent {
                    id: "ev_1".into(),
                    time_label: "12:15".into(),
                    title: "Lunch with Design Team".into(),
                    location: Some("Le Marais".into()),
                    transit_margin_min: Some(9),
                    status: TimelineEventStatus::Delayed,
                    corrective_action: Some("Switch to walking route".into()),
                }],
            }),
            // 0x09
            PrimitiveNode::ProjectMicroAction(ProjectMicroAction {
                project_id: "proj_lcbp".into(),
                title: "LCBP v0.1 Wire Audit".into(),
                category: "Engineering".into(),
                progress_pct: 85,
                next_action: "Sign off AEAD test vectors".into(),
                due_hint: Some("Today 18:00".into()),
                completed: false,
            }),
            // 0x0A
            PrimitiveNode::PriceComparator(PriceComparator {
                product_name: "Sony WH-1000XM6".into(),
                store_price_minor: 39_900,
                best_online_minor: 32_900,
                currency: "EUR".into(),
                merchant_online: "Fnac Direct".into(),
                price_history: vec![
                    PriceHistoryPoint {
                        date_label: "Nov".into(),
                        price_minor: 37_900,
                    },
                    PriceHistoryPoint {
                        date_label: "Dec".into(),
                        price_minor: 32_900,
                    },
                ],
                single_use_card_ready: true,
            }),
            // 0x0B
            PrimitiveNode::FilteredList(FilteredList {
                heading: "Nearby EV Chargers".into(),
                filter_tags: vec!["Fast".into(), "Type2".into()],
                items: vec![FilteredListItem {
                    id: "chg_1".into(),
                    title: "Ionity Bastille".into(),
                    subtitle: Some("350 kW · 3/4 free".into()),
                    price_label: Some("€0.59/kWh".into()),
                    tags: vec!["Fast".into()],
                    compatible: true,
                }],
            }),
            // 0x0C
            PrimitiveNode::QrPayBadge(QrPayBadge {
                label: "Split Request QR".into(),
                payload: "lcbp://pay/split/u2/3333/EUR".into(),
                share_url: Some("https://pay.liquid.os/s/abc".into()),
                nfc_ready: true,
                amount_minor: Some(3333),
                currency: Some("EUR".into()),
            }),
            // 0x0D
            PrimitiveNode::AlertBanner(AlertBanner {
                tone: SemanticTone::Alert,
                title: "Price Drop Detected".into(),
                message: "Save €70 online with single-use virtual card".into(),
                action_label: Some("Generate Card".into()),
                action_intent: Some("vault.issue_single_use_card".into()),
            }),
            // 0x0E
            PrimitiveNode::ProgressSkeleton(ProgressSkeleton {
                stage_label: "Streaming spatial telemetry".into(),
                progress_pct: 64,
                estimated_ms: Some(120),
            }),
            // 0x0F
            PrimitiveNode::ActionChipRow(ActionChipRow {
                chips: vec![
                    ActionChip {
                        id: "c1".into(),
                        label: "Split Evenly".into(),
                        intent_command: "split.rebalance_equal".into(),
                        tone: SemanticTone::Action,
                    },
                    ActionChip {
                        id: "c2".into(),
                        label: "Freeze Card".into(),
                        intent_command: "vault.freeze_card".into(),
                        tone: SemanticTone::Alert,
                    },
                ],
            }),
        ],
    }
}

#[test]
fn canonical_design_tokens_match_spec() {
    assert_eq!(TOKEN_BG_CANVAS, "#0A0F1D");
    assert_eq!(TOKEN_BG_SURFACE, "#151D2F");
    assert_eq!(TOKEN_BORDER_SUBTLE, "#26324D");
    assert_eq!(TOKEN_TEXT_PRIMARY, "#F8FAFC");
    assert_eq!(TOKEN_TEXT_SECONDARY, "#94A3B8");
    assert_eq!(TOKEN_ACCENT_ACTION, "#3B82F6");
    assert_eq!(TOKEN_ACCENT_FINANCE, "#10B981");
    assert_eq!(TOKEN_ACCENT_ALERT, "#F59E0B");

    assert_eq!(
        CANONICAL_PALETTE,
        [
            "#0A0F1D", "#151D2F", "#26324D", "#F8FAFC", "#94A3B8", "#3B82F6", "#10B981", "#F59E0B"
        ]
    );
    assert_eq!(DESIGN_TOKENS.bg_canvas, "#0A0F1D");
    assert_eq!(SemanticTone::Neutral.accent_hex(), "#94A3B8");
    assert_eq!(SemanticTone::Action.accent_hex(), "#3B82F6");
    assert_eq!(SemanticTone::Finance.accent_hex(), "#10B981");
    assert_eq!(SemanticTone::Alert.accent_hex(), "#F59E0B");
}

#[test]
fn all_15_primitives_tags_validation_and_binary_ast_roundtrip() {
    let card = sample_all_15_primitives_card();
    assert_eq!(card.nodes.len(), 15);
    for (idx, node) in card.nodes.iter().enumerate() {
        assert_eq!(node.tag(), (idx + 1) as u8);
    }

    CardValidator::validate(&card).expect("full 15-primitive card must validate");

    let ast_bytes = encode_card_ast(&card).expect("AST encode must succeed");
    let decoded = decode_card_ast(&ast_bytes).expect("AST decode must succeed");
    assert_eq!(decoded, card);

    // Verify Binary AST is significantly more compact than JSON and omits JSON text field keys.
    let json_bytes = serde_json::to_vec(&card).unwrap();
    assert!(
        ast_bytes.len() < json_bytes.len() / 2,
        "Binary AST ({} bytes) should be less than half of JSON ({} bytes)",
        ast_bytes.len(),
        json_bytes.len()
    );
    let raw_lossy = String::from_utf8_lossy(&ast_bytes);
    for forbidden_key in [
        "merchant_name",
        "hold_duration_ms",
        "route_polyline",
        "participants",
        "single_use_card_ready",
    ] {
        assert!(
            !raw_lossy.contains(forbidden_key),
            "Binary AST must not contain redundant JSON field key '{forbidden_key}'"
        );
    }
}

#[test]
fn patch_ast_roundtrip_and_atomic_apply() {
    let mut card = sample_all_15_primitives_card();
    let patch = CardPatch {
        card_id: card.card_id,
        target_revision: 1,
        ops: vec![
            PatchOp::SetHeader {
                title: "Updated Vault Deck".into(),
                subtitle: None,
            },
            PatchOp::SetTone {
                tone: SemanticTone::Action,
            },
            PatchOp::SetTtl { ttl_seconds: None },
            PatchOp::ReplaceNode {
                index: 0,
                node: PrimitiveNode::HeaderStat(HeaderStat {
                    title: "Safe-to-Spend".into(),
                    value: "1,372.00".into(),
                    unit: Some("EUR".into()),
                    delta_badge: None,
                    tone: SemanticTone::Action,
                }),
            },
            PatchOp::RemoveNode { index: 13 },
            PatchOp::AppendNode {
                node: PrimitiveNode::AlertBanner(AlertBanner {
                    tone: SemanticTone::Finance,
                    title: "Payment Verified".into(),
                    message: "Virtual card charged €48.50".into(),
                    action_label: None,
                    action_intent: None,
                }),
            },
        ],
    };

    let encoded = encode_patch_ast(&patch).unwrap();
    let decoded = decode_patch_ast(&encoded).unwrap();
    assert_eq!(decoded, patch);

    card.apply_patch(&decoded).unwrap();
    assert_eq!(card.revision, 2);
    assert_eq!(card.title, "Updated Vault Deck");
    assert_eq!(card.tone, SemanticTone::Action);

    // Invalid patch must NOT mutate card (atomic rollback).
    let snapshot = card.clone();
    let mut bad_pay = sample_pay_trigger();
    bad_pay.hold_duration_ms = 200;
    let invalid_patch = CardPatch {
        card_id: card.card_id,
        target_revision: 2,
        ops: vec![
            PatchOp::SetHeader {
                title: "Should Rollback".into(),
                subtitle: None,
            },
            PatchOp::AppendNode {
                node: PrimitiveNode::VerifiedPayTrigger(bad_pay),
            },
        ],
    };
    assert_eq!(
        card.apply_patch(&invalid_patch),
        Err(ValidationError::PayHoldDurationTooShort {
            hold_duration_ms: 200,
            min_ms: MIN_VERIFIED_PAY_HOLD_MS
        })
    );
    assert_eq!(card, snapshot);
}

#[test]
fn split_allocator_exact_cent_conservation_and_locks() {
    let mut split = SplitAllocator {
        total_minor: 1000, // €10.00 across 3 people -> 334, 333, 333
        currency: "EUR".into(),
        participants: vec![
            SplitParticipant {
                id: "a".into(),
                name: "A".into(),
                share_minor: 0,
                locked: false,
                paid: false,
            },
            SplitParticipant {
                id: "b".into(),
                name: "B".into(),
                share_minor: 0,
                locked: false,
                paid: false,
            },
            SplitParticipant {
                id: "c".into(),
                name: "C".into(),
                share_minor: 0,
                locked: false,
                paid: false,
            },
        ],
    };

    split.rebalance_equal().unwrap();
    assert_eq!(split.participants[0].share_minor, 334);
    assert_eq!(split.participants[1].share_minor, 333);
    assert_eq!(split.participants[2].share_minor, 333);
    assert!(split.validate_exact_sum().is_ok());

    // Update participant "a" to 500 -> locks "a", splits 500 across "b" and "c" (250, 250).
    split.update_participant_share("a", 500).unwrap();
    assert!(split.participants[0].locked);
    assert_eq!(split.participants[0].share_minor, 500);
    assert_eq!(split.participants[1].share_minor, 250);
    assert_eq!(split.participants[2].share_minor, 250);
    assert!(split.validate_exact_sum().is_ok());

    // Update participant "b" to 301 -> locks "b", "c" gets exact remainder 199.
    split.update_participant_share("b", 301).unwrap();
    assert_eq!(split.participants[0].share_minor, 500);
    assert_eq!(split.participants[1].share_minor, 301);
    assert_eq!(split.participants[2].share_minor, 199);
    assert!(split.validate_exact_sum().is_ok());

    // Over-allocating beyond total fails without mutating shares.
    assert!(matches!(
        split.update_participant_share("b", 600),
        Err(ValidationError::SplitFixedExceedsTotal { .. })
    ));
    assert!(split.validate_exact_sum().is_ok());

    // Paid participant cannot be altered.
    split.participants[2].paid = true;
    assert!(matches!(
        split.update_participant_share("c", 100),
        Err(ValidationError::SplitParticipantAlreadyPaid { .. })
    ));
}

#[test]
fn card_validator_enforces_security_and_structural_invariants() {
    let base_ephemeral = |node: PrimitiveNode| CardSchema {
        card_id: 99,
        title: "Test Card".into(),
        subtitle: None,
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Neutral,
        ttl_seconds: Some(60),
        revision: 1,
        nodes: vec![node],
    };

    // 1. VerifiedPayTrigger rules
    let mut pay = sample_pay_trigger();
    pay.hold_duration_ms = 799;
    assert_eq!(
        CardValidator::validate(&base_ephemeral(PrimitiveNode::VerifiedPayTrigger(
            pay.clone()
        ))),
        Err(ValidationError::PayHoldDurationTooShort {
            hold_duration_ms: 799,
            min_ms: 800
        })
    );
    pay.hold_duration_ms = 800;
    assert!(CardValidator::validate(&base_ephemeral(PrimitiveNode::VerifiedPayTrigger(
        pay.clone()
    )))
    .is_ok());

    for mutator in [
        (|p: &mut VerifiedPayTrigger| p.merchant_id.clear()) as fn(&mut VerifiedPayTrigger),
        |p| p.nonce_hex.clear(),
        |p| p.server_attestation_hex.clear(),
        |p| p.challenge_id.clear(),
    ] {
        let mut bad = sample_pay_trigger();
        mutator(&mut bad);
        assert!(matches!(
            CardValidator::validate(&base_ephemeral(PrimitiveNode::VerifiedPayTrigger(bad))),
            Err(ValidationError::PayMissingRequiredField { .. })
        ));
    }

    let mut zero_amt = sample_pay_trigger();
    zero_amt.amount_minor = 0;
    assert_eq!(
        CardValidator::validate(&base_ephemeral(PrimitiveNode::VerifiedPayTrigger(zero_amt))),
        Err(ValidationError::PayInvalidAmount { amount_minor: 0 })
    );

    let mut bad_ccy = sample_pay_trigger();
    bad_ccy.currency = "eur".into();
    assert!(matches!(
        CardValidator::validate(&base_ephemeral(PrimitiveNode::VerifiedPayTrigger(bad_ccy))),
        Err(ValidationError::InvalidCurrency { .. })
    ));

    // 2. OptionSelector rules (must have 2..=4 options)
    let mut opt_one = sample_option_selector();
    opt_one.options.truncate(1);
    assert_eq!(
        CardValidator::validate(&base_ephemeral(PrimitiveNode::OptionSelector(opt_one))),
        Err(ValidationError::OptionSelectorInvalidCount { count: 1 })
    );

    let mut opt_five = sample_option_selector();
    for i in 3..=5 {
        opt_five.options.push(SelectableOption {
            id: format!("opt_{i}"),
            title: format!("Option {i}"),
            subtitle: None,
            badge: None,
            metric: None,
            price_minor: None,
            currency: None,
        });
    }
    assert_eq!(
        CardValidator::validate(&base_ephemeral(PrimitiveNode::OptionSelector(opt_five))),
        Err(ValidationError::OptionSelectorInvalidCount { count: 5 })
    );

    let mut opt_bad_sel = sample_option_selector();
    opt_bad_sel.selected_id = Some("nonexistent".into());
    assert!(matches!(
        CardValidator::validate(&base_ephemeral(PrimitiveNode::OptionSelector(opt_bad_sel))),
        Err(ValidationError::OptionSelectorUnknownSelectedId { .. })
    ));

    // 3. SplitAllocator exact sum rule
    let mut bad_split = sample_split_allocator();
    bad_split.participants[0].share_minor += 1;
    assert!(matches!(
        CardValidator::validate(&base_ephemeral(PrimitiveNode::SplitAllocator(bad_split))),
        Err(ValidationError::SplitSumMismatch {
            total_minor: 10_000,
            actual_sum: 10_001
        })
    ));
}

#[test]
fn end_to_end_lcbp_encrypted_ast_roundtrip() {
    let key = [0x5Au8; 32];
    let card = sample_all_15_primitives_card();
    let frame = card_to_lcbp_frame(&card).unwrap();
    assert_eq!(frame.frame_type, FrameType::CardInit);

    let patch = CardPatch {
        card_id: card.card_id,
        target_revision: 1,
        ops: vec![PatchOp::SetTone {
            tone: SemanticTone::Action,
        }],
    };
    let patch_frame = patch_to_lcbp_frame(&patch).unwrap();
    assert_eq!(patch_frame.frame_type, FrameType::ComponentPatch);

    let wire0 = encode_frame(&key, 0, &frame).unwrap();
    let wire1 = encode_frame(&key, 1, &patch_frame).unwrap();

    // Direct single-frame decode
    let f0 = decode_frame(&key, 0, &wire0).unwrap();
    let mut reconstructed = decode_card_ast(&f0.payload).unwrap();
    assert_eq!(reconstructed, card);

    // Chunked streaming decode of both frames
    let mut stream = Vec::new();
    stream.extend_from_slice(&wire0);
    stream.extend_from_slice(&wire1);

    let mut decoder = LcbpStreamDecoder::new(key);
    let mut received = Vec::new();
    for chunk in stream.chunks(17) {
        received.extend(decoder.feed(chunk).unwrap());
    }
    assert_eq!(received.len(), 2);

    let decoded_patch = decode_patch_ast(&received[1].payload).unwrap();
    reconstructed.apply_patch(&decoded_patch).unwrap();
    assert_eq!(reconstructed.tone, SemanticTone::Action);
    assert_eq!(reconstructed.revision, 2);
}

#[test]
fn malformed_ast_corpus_returns_errors_without_panicking() {
    let card_bytes = encode_card_ast(&sample_all_15_primitives_card()).unwrap();
    // Truncating at every byte offset must return Err, never panic.
    for cut in 0..card_bytes.len() {
        assert!(decode_card_ast(&card_bytes[..cut]).is_err());
    }
    // Trailing byte must return TrailingBytes.
    let mut with_trailing = card_bytes.clone();
    with_trailing.push(0x00);
    assert_eq!(
        decode_card_ast(&with_trailing),
        Err(AstCodecError::TrailingBytes { remaining: 1 })
    );
    // Wrong kind (decoding Card as Patch).
    assert!(matches!(
        decode_patch_ast(&card_bytes),
        Err(AstCodecError::UnexpectedKind { .. })
    ));
}

proptest! {
    #[test]
    fn prop_split_allocator_always_conserves_exact_cents(
        total_minor in 0i64..=10_000_000,
        n_participants in 1usize..=25,
        updates in prop::collection::vec((0usize..25, 0i64..=1_000_000), 0..=8),
    ) {
        let participants: Vec<SplitParticipant> = (0..n_participants)
            .map(|i| SplitParticipant {
                id: format!("p{i}"),
                name: format!("User {i}"),
                share_minor: 0,
                locked: false,
                paid: false,
            })
            .collect();

        let mut split = SplitAllocator {
            total_minor,
            currency: "EUR".into(),
            participants,
        };

        split.rebalance_equal().unwrap();
        prop_assert!(split.validate_exact_sum().is_ok());
        let sum: i128 = split.participants.iter().map(|p| i128::from(p.share_minor)).sum();
        prop_assert_eq!(sum, i128::from(total_minor));

        for (raw_idx, share) in updates {
            let idx = raw_idx % n_participants;
            let pid = format!("p{idx}");
            let before = split.clone();
            match split.update_participant_share(&pid, share) {
                Ok(()) => {
                    prop_assert!(split.validate_exact_sum().is_ok());
                    let s: i128 = split.participants.iter().map(|p| i128::from(p.share_minor)).sum();
                    prop_assert_eq!(s, i128::from(total_minor));
                }
                Err(_) => {
                    // Failed update must preserve valid conservation state.
                    prop_assert_eq!(split.clone(), before);
                    prop_assert!(split.validate_exact_sum().is_ok());
                }
            }
        }
    }

    #[test]
    fn prop_ast_decoders_never_panic_on_arbitrary_bytes(
        raw in prop::collection::vec(any::<u8>(), 0..=512),
    ) {
        let _ = decode_card_ast(&raw);
        let _ = decode_patch_ast(&raw);
    }
}

fn sample_new_6_primitives_card() -> CardSchema {
    CardSchema {
        card_id: 0x0010_0015_CAFE_BABE,
        title: "Generative Primitives Deck".into(),
        subtitle: Some("Primitives 0x10..=0x15".into()),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: SemanticTone::Action,
        ttl_seconds: Some(600),
        revision: 1,
        nodes: vec![
            // 0x10 WeatherWidget
            PrimitiveNode::WeatherWidget(WeatherWidget {
                city: "Paris".into(),
                country: "France".into(),
                condition: "Averses éparses".into(),
                icon_kind: "rain_cloud".into(),
                temp_c: 14,
                feels_like_c: 12,
                humidity_pct: 78,
                wind_kmh: 22,
                uv_index: 3,
                advice: "Prenez un parapluie pour le retour à 18h15.".into(),
                hourly: vec![
                    HourlyWeather {
                        hour: "16:00".into(),
                        temp_c: 15,
                        precip_pct: 20,
                    },
                    HourlyWeather {
                        hour: "18:00".into(),
                        temp_c: 13,
                        precip_pct: 80,
                    },
                ],
                daily: vec![
                    DailyWeather {
                        day: "Ven".into(),
                        icon_kind: "rain_cloud".into(),
                        low_c: 9,
                        high_c: 16,
                        precip_pct: 75,
                    },
                    DailyWeather {
                        day: "Sam".into(),
                        icon_kind: "sun".into(),
                        low_c: -2,
                        high_c: 8,
                        precip_pct: 10,
                    },
                ],
            }),
            // 0x11 CalculatorCard
            PrimitiveNode::CalculatorCard(CalculatorCard {
                title: "Simulateur Crédit Immobilier".into(),
                expression: "P * r / (1 - (1 + r)^-n)".into(),
                result_display: "1 452,80".into(),
                unit: Some("EUR/mois".into()),
                mode: "mortgage".into(),
                formula_steps: vec![
                    "Capital emprunté : 280 000 €".into(),
                    "Taux annuel : 3,40 % sur 25 ans".into(),
                ],
                sliders: vec![
                    CalcSlider {
                        id: "principal".into(),
                        label: "Montant".into(),
                        value: 280_000.0,
                        min: 50_000.0,
                        max: 1_000_000.0,
                        step: 5_000.0,
                        unit: "€".into(),
                    },
                    CalcSlider {
                        id: "years".into(),
                        label: "Durée".into(),
                        value: 25.0,
                        min: 5.0,
                        max: 30.0,
                        step: 1.0,
                        unit: "ans".into(),
                    },
                ],
            }),
            // 0x12 QuizCard
            PrimitiveNode::QuizCard(QuizCard {
                topic: "Architecture Rust & Sécurité".into(),
                mode: "knowledge_check".into(),
                intro: "Testez vos connaissances sur le modèle mémoire Rust.".into(),
                questions: vec![QuizQuestion {
                    id: "q1".into(),
                    prompt: "Quelle garantie offre le borrow checker à la compilation ?".into(),
                    options: vec![
                        QuizOption {
                            id: "a".into(),
                            label: "Absence de data races".into(),
                            detail: Some("Vérifié statiquement".into()),
                        },
                        QuizOption {
                            id: "b".into(),
                            label: "Garbage collector temps réel".into(),
                            detail: None,
                        },
                    ],
                    correct_option_id: Some("a".into()),
                    explanation: "Le borrow checker garantit l'unicité des références mutables."
                        .into(),
                }],
            }),
            // 0x13 KnowledgeCard
            PrimitiveNode::KnowledgeCard(KnowledgeCard {
                entity_title: "Les Champs-Élysées".into(),
                category_badge: "Monument · Paris".into(),
                subtitle: "Avenue emblématique du 8e arrondissement".into(),
                summary: "Relie la place de la Concorde à la place Charles-de-Gaulle sur 1,91 km."
                    .into(),
                image_key: Some("champs_elysees".into()),
                key_facts: vec![
                    KeyFact {
                        label: "Longueur".into(),
                        value: "1,91 km".into(),
                    },
                    KeyFact {
                        label: "Largeur".into(),
                        value: "70 m".into(),
                    },
                ],
                sections: vec![KnowledgeSection {
                    heading: "Histoire".into(),
                    body: "Tracé dessiné par André Le Nôtre en 1667.".into(),
                }],
                sources: vec![KnowledgeSource {
                    title: "Ville de Paris — Patrimoine".into(),
                    domain: "paris.fr".into(),
                }],
            }),
            // 0x14 DataTable
            PrimitiveNode::DataTable(DataTable {
                caption: "Comparatif Smartphones Flagship".into(),
                columns: vec!["Critère".into(), "iPhone 16 Pro".into(), "Pixel 9 Pro".into()],
                rows: vec![
                    vec!["Écran".into(), "6,3\" OLED 120Hz".into(), "6,3\" LTPO 120Hz".into()],
                    vec!["Puce".into(), "Apple A18 Pro".into(), "Google Tensor G4".into()],
                ],
                highlight_row: Some(1),
            }),
            // 0x15 PermissionGateCard
            PrimitiveNode::PermissionGateCard(PermissionGateCard {
                request_id: "perm_adobe_cap_01".into(),
                domain: "Finances".into(),
                app_name: "VaultPay · Carte Virtuelle".into(),
                action_title: "Plafonner la carte Adobe Creative à 23,99 €".into(),
                reasoning: "Hausse tarifaire détectée (+4 €/mois dans 3 jours).".into(),
                impact_summary: "Bloque tout prélèvement supérieur à 23,99 € sur la carte *4821."
                    .into(),
                risk_level: "Modéré".into(),
                reversible: true,
                data_accessed: vec![
                    "Abonnement Adobe Creative".into(),
                    "Plafond carte virtuelle *4821".into(),
                ],
                current_autonomy_level: 1,
                status: "En attente".into(),
                action_command: "vault.cap_subscription:sub_adobe:2399".into(),
            }),
        ],
    }
}

#[test]
fn new_6_primitives_tags_validation_and_binary_ast_roundtrip() {
    let card = sample_new_6_primitives_card();
    assert_eq!(card.nodes.len(), 6);
    let expected_tags = [0x10u8, 0x11, 0x12, 0x13, 0x14, 0x15];
    let expected_names = [
        "WeatherWidget",
        "CalculatorCard",
        "QuizCard",
        "KnowledgeCard",
        "DataTable",
        "PermissionGateCard",
    ];
    for (idx, node) in card.nodes.iter().enumerate() {
        assert_eq!(node.tag(), expected_tags[idx]);
        assert_eq!(node.kind_name(), expected_names[idx]);
    }

    CardValidator::validate(&card).expect("all 6 new primitives must validate");

    let ast_bytes = encode_card_ast(&card).expect("AST encode must succeed for 0x10..=0x15");
    let decoded = decode_card_ast(&ast_bytes).expect("AST decode must succeed for 0x10..=0x15");
    assert_eq!(decoded, card);

    // Every truncation offset must cleanly return Err without panicking.
    for cut in 0..ast_bytes.len() {
        assert!(decode_card_ast(&ast_bytes[..cut]).is_err());
    }

    // Verify Binary AST is more compact than JSON.
    let json_bytes = serde_json::to_vec(&card).unwrap();
    assert!(
        ast_bytes.len() < json_bytes.len(),
        "Binary AST ({}) should be smaller than JSON ({})",
        ast_bytes.len(),
        json_bytes.len()
    );
}

#[test]
fn new_6_primitives_validator_rejects_invalid_states() {
    // 0x10 WeatherWidget: humidity > 100 and low_c > high_c
    let mut bad_weather = match sample_new_6_primitives_card().nodes.remove(0) {
        PrimitiveNode::WeatherWidget(w) => w,
        _ => unreachable!(),
    };
    bad_weather.humidity_pct = 105;
    assert!(matches!(
        CardValidator::validate_node(&PrimitiveNode::WeatherWidget(bad_weather.clone())),
        Err(ValidationError::PercentageOutOfRange { .. })
    ));
    bad_weather.humidity_pct = 50;
    bad_weather.daily[0].low_c = 25;
    bad_weather.daily[0].high_c = 10;
    assert!(matches!(
        CardValidator::validate_node(&PrimitiveNode::WeatherWidget(bad_weather)),
        Err(ValidationError::InvalidTemperatureRange { low_c: 25, high_c: 10 })
    ));

    // 0x11 CalculatorCard: out-of-range slider & non-positive step
    let mut bad_calc = match sample_new_6_primitives_card().nodes.remove(1) {
        PrimitiveNode::CalculatorCard(c) => c,
        _ => unreachable!(),
    };
    bad_calc.sliders[0].value = 2_000_000.0;
    assert!(matches!(
        CardValidator::validate_node(&PrimitiveNode::CalculatorCard(bad_calc.clone())),
        Err(ValidationError::InvalidCalcSlider { .. })
    ));
    bad_calc.sliders[0].value = 100_000.0;
    bad_calc.sliders[0].step = 0.0;
    assert!(matches!(
        CardValidator::validate_node(&PrimitiveNode::CalculatorCard(bad_calc)),
        Err(ValidationError::InvalidCalcSlider { .. })
    ));

    // 0x12 QuizCard: empty questions & invalid correct_option_id
    let mut bad_quiz = match sample_new_6_primitives_card().nodes.remove(2) {
        PrimitiveNode::QuizCard(q) => q,
        _ => unreachable!(),
    };
    bad_quiz.questions[0].correct_option_id = Some("does_not_exist".into());
    assert!(matches!(
        CardValidator::validate_node(&PrimitiveNode::QuizCard(bad_quiz.clone())),
        Err(ValidationError::QuizInvalidQuestion { .. })
    ));
    bad_quiz.questions.clear();
    assert_eq!(
        CardValidator::validate_node(&PrimitiveNode::QuizCard(bad_quiz)),
        Err(ValidationError::QuizEmptyQuestions)
    );

    // 0x13 KnowledgeCard: empty summary
    let mut bad_know = match sample_new_6_primitives_card().nodes.remove(3) {
        PrimitiveNode::KnowledgeCard(k) => k,
        _ => unreachable!(),
    };
    bad_know.summary = "   ".into();
    assert!(matches!(
        CardValidator::validate_node(&PrimitiveNode::KnowledgeCard(bad_know)),
        Err(ValidationError::MissingRequiredField {
            primitive: "KnowledgeCard",
            field: "summary"
        })
    ));

    // 0x14 DataTable: mismatched row width & highlight_row out of bounds
    let mut bad_table = match sample_new_6_primitives_card().nodes.remove(4) {
        PrimitiveNode::DataTable(t) => t,
        _ => unreachable!(),
    };
    bad_table.highlight_row = Some(9);
    assert_eq!(
        CardValidator::validate_node(&PrimitiveNode::DataTable(bad_table.clone())),
        Err(ValidationError::DataTableHighlightOutOfBounds {
            index: 9,
            row_count: 2
        })
    );
    bad_table.highlight_row = None;
    bad_table.rows[1].pop();
    assert_eq!(
        CardValidator::validate_node(&PrimitiveNode::DataTable(bad_table)),
        Err(ValidationError::DataTableRowWidthMismatch {
            row_index: 1,
            expected: 3,
            actual: 2
        })
    );

    // 0x15 PermissionGateCard: autonomy level > 3 & missing reasoning
    let mut bad_perm = match sample_new_6_primitives_card().nodes.remove(5) {
        PrimitiveNode::PermissionGateCard(p) => p,
        _ => unreachable!(),
    };
    bad_perm.current_autonomy_level = 4;
    assert_eq!(
        CardValidator::validate_node(&PrimitiveNode::PermissionGateCard(bad_perm.clone())),
        Err(ValidationError::PermissionInvalidAutonomyLevel { level: 4 })
    );
    bad_perm.current_autonomy_level = 2;
    bad_perm.reasoning.clear();
    assert!(matches!(
        CardValidator::validate_node(&PrimitiveNode::PermissionGateCard(bad_perm)),
        Err(ValidationError::MissingRequiredField {
            primitive: "PermissionGateCard",
            field: "reasoning"
        })
    ));
}
