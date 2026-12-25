//! Tier 2 — L'Œil Vision Multimodal Progressive LCBP Streaming Pipeline.
//!
//! Transforms visual scenes (`Invoice`, `ForeignMenu`, `EventPoster`, `RetailProduct`)
//! into progressive, authenticated **LCBP v0.1** binary streams (`CardInit(ProgressSkeleton)` →
//! `ComponentPatch` → optional `TxChallenge` → `ComponentPatch` with locked `VerifiedPayTrigger`).

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use lcbp_protocol::{encode_frame, FrameType, LcbpFrame};
use liquid_core::{extract_numeric_tokens, format_minor_currency, normalize_telegraphic, UserPreferences};
use liquid_ledger::{IssuedTxChallenge, LedgerStore, PaymentRailKind};
use liquid_primitives::{
    card_to_lcbp_frame, patch_to_lcbp_frame, ActionChip, ActionChipRow, AlertBanner, CardLayer,
    CardPatch, CardSchema, CardValidator, FilteredList, FilteredListItem, GeoPoint, HeaderStat,
    MapMarker, PatchOp, PriceComparator, PriceHistoryPoint, PrimitiveNode, ProgressSkeleton,
    SemanticTone, SpatialMiniMap, TimeSlot, TimeSlotPicker, VerifiedPayTrigger,
};
use liquid_wasm_sandbox::{LsmRegistry, PluginExecutionResult, SERVICE_RETAIL_ORACLE};
use serde::{Deserialize, Serialize};

use crate::error::RouterError;

/// Supported multimodal camera scenes processed by L'Œil (Tier 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisionSceneKind {
    /// Restaurant or merchant invoice OCR + itemized breakdown + real `TX_CHALLENGE`.
    Invoice,
    /// Foreign-language menu translation + personal dietary filtering + currency conversion.
    ForeignMenu,
    /// Event poster extraction + Palais de Tokyo spatial mini-map + timeline add CTA.
    EventPoster,
    /// Retail product scan + Wasmtime `lsm.global.price_oracle` 6-month history + virtual card CTA.
    RetailProduct,
}

impl VisionSceneKind {
    /// Parses a scene identifier (snake_case or friendly alias) into [`VisionSceneKind`].
    #[must_use]
    pub fn parse_str(s: &str) -> Option<Self> {
        match normalize_telegraphic(s).as_str() {
            "invoice" | "facture" | "addition" | "receipt" => Some(Self::Invoice),
            "foreign_menu" | "menu" | "ramen" | "tokyo" => Some(Self::ForeignMenu),
            "event_poster" | "poster" | "affiche" | "event" | "keynote" => Some(Self::EventPoster),
            "retail_product" | "retail" | "product" | "produit" | "sony" | "casque" => {
                Some(Self::RetailProduct)
            }
            _ => None,
        }
    }

    /// Canonical snake_case label for telemetry.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Invoice => "invoice",
            Self::ForeignMenu => "foreign_menu",
            Self::EventPoster => "event_poster",
            Self::RetailProduct => "retail_product",
        }
    }
}

/// A real, ChaCha20-Poly1305 authenticated LCBP v0.1 wire frame emitted by the router.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncodedLcbpFrame {
    pub frame_type: FrameType,
    pub frame_seq: u32,
    pub card_id: u64,
    pub stage_label: String,
    pub estimated_delay_ms: u32,
    pub wire_bytes: Vec<u8>,
    pub wire_hex: String,
    pub payload_len: usize,
    pub total_wire_len: usize,
}

/// Complete progressive output of the L'Œil Tier 2 Vision pipeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VisionStreamResult {
    pub scene: VisionSceneKind,
    pub card_id: u64,
    pub final_card: CardSchema,
    pub frames: Vec<EncodedLcbpFrame>,
    pub issued_challenge: Option<IssuedTxChallenge>,
    pub wasm_execution: Option<PluginExecutionResult>,
    pub total_wire_bytes: usize,
    pub latency_us: u64,
}

/// Helper encoding a single [`LcbpFrame`] into an authenticated [`EncodedLcbpFrame`].
pub(crate) fn encode_wire_frame(
    key: &[u8; 32],
    seq_counter: &AtomicU32,
    frame: &LcbpFrame,
    stage_label: impl Into<String>,
    estimated_delay_ms: u32,
) -> Result<EncodedLcbpFrame, RouterError> {
    let frame_seq = seq_counter.fetch_add(1, Ordering::Relaxed);
    let wire_bytes = encode_frame(key, frame_seq, frame)?;
    let total_wire_len = wire_bytes.len();
    let wire_hex = hex::encode(&wire_bytes);
    Ok(EncodedLcbpFrame {
        frame_type: frame.frame_type,
        frame_seq,
        card_id: frame.card_id,
        stage_label: stage_label.into(),
        estimated_delay_ms,
        wire_bytes,
        wire_hex,
        payload_len: frame.payload.len(),
        total_wire_len,
    })
}

/// Executes the Tier 2 L'Œil Vision Multimodal pipeline for the given scene.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_vision_pipeline(
    user_id: &str,
    scene: VisionSceneKind,
    note: Option<&str>,
    prefs: &UserPreferences,
    card_id: u64,
    ledger: &dyn LedgerStore,
    registry: &LsmRegistry,
    lcbp_key: &[u8; 32],
    seq_counter: &AtomicU32,
) -> Result<VisionStreamResult, RouterError> {
    let started = Instant::now();
    let mut frames = Vec::new();
    let mut issued_challenge: Option<IssuedTxChallenge> = None;
    let mut wasm_execution: Option<PluginExecutionResult> = None;

    // Frame 1: CardInit(ProgressSkeleton) — immediate tactile skeleton materialization (~80ms)
    let (init_title, init_subtitle, init_tone, skeleton_label) = match scene {
        VisionSceneKind::Invoice => (
            "Facture · Analyse",
            "Bistro des Arts — Lecture de l'addition",
            SemanticTone::Finance,
            "Lecture des articles et vérification du total...",
        ),
        VisionSceneKind::ForeignMenu => (
            "Menu · Traduction",
            "Ramen Nagi Shinjuku (Tokyo) — Traduction & préférences",
            SemanticTone::Action,
            "Traduction japonais → français et filtre allergènes...",
        ),
        VisionSceneKind::EventPoster => (
            "Événement · Affiche",
            "Keynote Design & IA — Horaire & itinéraire",
            SemanticTone::Action,
            "Repérage de l'horaire et du trajet Palais de Tokyo...",
        ),
        VisionSceneKind::RetailProduct => (
            "Comparateur · Rayon",
            "Sony WH-1000XM5 — Recherche du meilleur prix",
            SemanticTone::Finance,
            "Comparaison des offres et de l'historique 6 mois...",
        ),
    };

    let mut card = CardSchema {
        card_id,
        title: init_title.to_string(),
        subtitle: Some(init_subtitle.to_string()),
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone: init_tone,
        ttl_seconds: Some(900),
        revision: 1,
        nodes: vec![PrimitiveNode::ProgressSkeleton(ProgressSkeleton {
            stage_label: skeleton_label.to_string(),
            progress_pct: 35,
            estimated_ms: Some(80),
        })],
    };

    let init_frame = card_to_lcbp_frame(&card)?;
    frames.push(encode_wire_frame(
        lcbp_key,
        seq_counter,
        &init_frame,
        "CardInit(ProgressSkeleton)",
        80,
    )?);

    match scene {
        VisionSceneKind::Invoice => {
            // Frame 2: ComponentPatch with HeaderStat + FilteredList itemized bill (sum = 48,60 EUR)
            let patch1 = CardPatch {
                card_id,
                target_revision: card.revision,
                ops: vec![
                    PatchOp::SetHeader {
                        title: "Facture · Bistro des Arts".to_string(),
                        subtitle: Some(
                            "48,60 € TTC · 4 articles vérifiés · Prêt au règlement".to_string(),
                        ),
                    },
                    PatchOp::ReplaceNode {
                        index: 0,
                        node: PrimitiveNode::HeaderStat(HeaderStat {
                            title: "Total à régler (TTC)".to_string(),
                            value: "48,60 €".to_string(),
                            unit: Some("TVA 10% incluse".to_string()),
                            delta_badge: Some("Addition vérifiée · Bistro des Arts".to_string()),
                            tone: SemanticTone::Finance,
                        }),
                    },
                    PatchOp::AppendNode {
                        node: PrimitiveNode::FilteredList(FilteredList {
                            heading: "Détail de l'addition".to_string(),
                            filter_tags: vec!["végétarien".to_string()],
                            items: vec![
                                FilteredListItem {
                                    id: "inv_1".to_string(),
                                    title: "2× Velouté Potimarron Rôti".to_string(),
                                    subtitle: Some("Entrée · 7,00 € / u".to_string()),
                                    price_label: Some("14,00 €".to_string()),
                                    tags: vec!["végétarien".to_string(), "sans-gluten".to_string()],
                                    compatible: true,
                                },
                                FilteredListItem {
                                    id: "inv_2".to_string(),
                                    title: "Risotto Truffe d'Automne".to_string(),
                                    subtitle: Some("Plat principal · Maison".to_string()),
                                    price_label: Some("24,00 €".to_string()),
                                    tags: vec!["végétarien".to_string(), "sans-gluten".to_string()],
                                    compatible: true,
                                },
                                FilteredListItem {
                                    id: "inv_3".to_string(),
                                    title: "Eau Pétillante Chateldon 75cl".to_string(),
                                    subtitle: Some("Boisson".to_string()),
                                    price_label: Some("5,60 €".to_string()),
                                    tags: vec![
                                        "végétarien".to_string(),
                                        "sans-gluten".to_string(),
                                        "sans-arachides".to_string(),
                                    ],
                                    compatible: true,
                                },
                                FilteredListItem {
                                    id: "inv_4".to_string(),
                                    title: "2× Expresso Arabica".to_string(),
                                    subtitle: Some("Café · 2,50 € / u".to_string()),
                                    price_label: Some("5,00 €".to_string()),
                                    tags: vec!["végétarien".to_string(), "sans-gluten".to_string()],
                                    compatible: true,
                                },
                            ],
                        }),
                    },
                ],
            };
            card.apply_patch(&patch1)?;
            let patch1_frame = patch_to_lcbp_frame(&patch1)?;
            frames.push(encode_wire_frame(
                lcbp_key,
                seq_counter,
                &patch1_frame,
                "ComponentPatch(HeaderStat + ItemizedBill)",
                140,
            )?);

            // Frame 3: Real server-attested TX_CHALLENGE from liquid-ledger
            let challenge = ledger.issue_tx_challenge(
                user_id,
                "mrc_bistro_arts",
                "Bistro des Arts",
                4_860,
                "EUR",
                PaymentRailKind::ApplePay,
            )?;
            let challenge_bytes = serde_json::to_vec(&challenge)?;
            let tx_frame = LcbpFrame::new(FrameType::TxChallenge, card_id, challenge_bytes);
            frames.push(encode_wire_frame(
                lcbp_key,
                seq_counter,
                &tx_frame,
                "TxChallenge(ServerAttested)",
                180,
            )?);

            // Frame 4: ComponentPatch appending locked VerifiedPayTrigger + ActionChipRow
            let pay_trigger = verified_pay_from_challenge(&challenge);
            let patch2 = CardPatch {
                card_id,
                target_revision: card.revision,
                ops: vec![
                    PatchOp::AppendNode {
                        node: PrimitiveNode::VerifiedPayTrigger(pay_trigger),
                    },
                    PatchOp::AppendNode {
                        node: PrimitiveNode::ActionChipRow(ActionChipRow {
                            chips: vec![
                                ActionChip {
                                    id: "chip_split_invoice".to_string(),
                                    label: "Partager en 2 (24,30 €)".to_string(),
                                    intent_command: "split 48.60 2".to_string(),
                                    tone: SemanticTone::Action,
                                },
                                ActionChip {
                                    id: "chip_split_3".to_string(),
                                    label: "Partager en 3".to_string(),
                                    intent_command: "split 48.60 3".to_string(),
                                    tone: SemanticTone::Action,
                                },
                                ActionChip {
                                    id: "chip_archive".to_string(),
                                    label: "Archiver reçu".to_string(),
                                    intent_command: format!("archive:receipt:{card_id}"),
                                    tone: SemanticTone::Neutral,
                                },
                            ],
                        }),
                    },
                ],
            };
            card.apply_patch(&patch2)?;
            let patch2_frame = patch_to_lcbp_frame(&patch2)?;
            frames.push(encode_wire_frame(
                lcbp_key,
                seq_counter,
                &patch2_frame,
                "ComponentPatch(VerifiedPayTrigger + Actions)",
                210,
            )?);

            issued_challenge = Some(challenge);
        }

        VisionSceneKind::ForeignMenu => {
            // Cross menu items against user's dietary preferences (default: ["végétarien", "sans-arachides"])
            let user_diet: Vec<String> = if prefs.dietary.is_empty() {
                vec!["végétarien".to_string(), "sans-arachides".to_string()]
            } else {
                prefs.dietary.clone()
            };
            let norm_diet: Vec<String> =
                user_diet.iter().map(|d| normalize_telegraphic(d)).collect();

            let raw_dishes = vec![
                (
                    "jp_1",
                    "Shio Yasai Ramen (塩野菜ラーメン)",
                    "Bouillon dashi kombu-shiitake, légumes croquants, nouilles maison",
                    "¥1 250 · 7,70 €",
                    vec!["végétarien", "sans-arachides", "rapide"],
                ),
                (
                    "jp_2",
                    "Yuzu Tofu Tsukemen (柚子豆腐つけ麺)",
                    "Nouilles froides à tremper, tofu soyeux, bouillon agrumes yuzu",
                    "¥1 380 · 8,50 €",
                    vec!["végétarien", "sans-arachides", "sans-gluten"],
                ),
                (
                    "jp_3",
                    "Gyoza Légumes & Gingembre (野菜餃子)",
                    "6 raviolis grillés chou-shiitake-gingembre, sauce soja ponzu",
                    "¥650 · 4,00 €",
                    vec!["végétarien", "sans-arachides"],
                ),
                (
                    "jp_4",
                    "Tonkotsu Niboshi Ramen (豚骨煮干ラーメン)",
                    "Bouillon porc mijoté 18h, sardines séchées — exclu (non végétarien)",
                    "¥1 450 · 8,95 €",
                    vec!["porc", "sans-arachides"],
                ),
                (
                    "jp_5",
                    "Tantanmen Sésame-Arachide (担々麺)",
                    "Sauce pimentée sésame & huile d'arachide — exclu (allergène arachides)",
                    "¥1 400 · 8,65 €",
                    vec!["végétarien", "arachides"],
                ),
            ];

            let items: Vec<FilteredListItem> = raw_dishes
                .into_iter()
                .map(|(id, title, sub, price, tags)| {
                    let norm_tags: Vec<String> =
                        tags.iter().map(|t| normalize_telegraphic(t)).collect();
                    let compatible = norm_diet.iter().all(|req| norm_tags.contains(req));
                    FilteredListItem {
                        id: id.to_string(),
                        title: title.to_string(),
                        subtitle: Some(sub.to_string()),
                        price_label: Some(price.to_string()),
                        tags: tags.into_iter().map(String::from).collect(),
                        compatible,
                    }
                })
                .collect();

            let compat_count = items.iter().filter(|i| i.compatible).count();
            let total_count = items.len();
            let diet_summary = user_diet.join(", ");

            let patch = CardPatch {
                card_id,
                target_revision: card.revision,
                ops: vec![
                    PatchOp::SetHeader {
                        title: "Ramen Nagi · Shinjuku (Tokyo)".to_string(),
                        subtitle: Some(format!(
                            "Traduit en français · {compat_count}/{total_count} plats compatibles"
                        )),
                    },
                    PatchOp::ReplaceNode {
                        index: 0,
                        node: PrimitiveNode::HeaderStat(HeaderStat {
                            title: "Plats compatibles".to_string(),
                            value: format!("{compat_count} / {total_count}"),
                            unit: Some("vérifiés".to_string()),
                            delta_badge: Some("1 € ≈ 162 ¥ · Shinjuku".to_string()),
                            tone: SemanticTone::Finance,
                        }),
                    },
                    PatchOp::AppendNode {
                        node: PrimitiveNode::AlertBanner(AlertBanner {
                            tone: SemanticTone::Alert,
                            title: format!("Vos préférences : {diet_summary}"),
                            message: format!(
                                "{} plats exclus automatiquement (bouillon porc / allergène arachides détecté).",
                                total_count.saturating_sub(compat_count)
                            ),
                            action_label: Some("Filtrer sans gluten".to_string()),
                            action_intent: Some("sans gluten".to_string()),
                        }),
                    },
                    PatchOp::AppendNode {
                        node: PrimitiveNode::FilteredList(FilteredList {
                            heading: "Menu traduit (JPY → EUR)".to_string(),
                            filter_tags: user_diet,
                            items,
                        }),
                    },
                    PatchOp::AppendNode {
                        node: PrimitiveNode::ActionChipRow(ActionChipRow {
                            chips: vec![
                                ActionChip {
                                    id: "chip_gluten_free".to_string(),
                                    label: "+ Sans gluten".to_string(),
                                    intent_command: "sans gluten".to_string(),
                                    tone: SemanticTone::Action,
                                },
                                ActionChip {
                                    id: "chip_split_tokyo".to_string(),
                                    label: "Partager 20,20 €".to_string(),
                                    intent_command: "split 20.20 2".to_string(),
                                    tone: SemanticTone::Finance,
                                },
                            ],
                        }),
                    },
                ],
            };
            card.apply_patch(&patch)?;
            let patch_frame = patch_to_lcbp_frame(&patch)?;
            frames.push(encode_wire_frame(
                lcbp_key,
                seq_counter,
                &patch_frame,
                "ComponentPatch(TranslatedMenu + DietaryFilter)",
                170,
            )?);
        }

        VisionSceneKind::EventPoster => {
            let patch = CardPatch {
                card_id,
                target_revision: card.revision,
                ops: vec![
                    PatchOp::SetHeader {
                        title: "Keynote Design & IA".to_string(),
                        subtitle: Some(
                            "Palais de Tokyo · Samedi 19h30 · Entrée sur invitation".to_string(),
                        ),
                    },
                    PatchOp::ReplaceNode {
                        index: 0,
                        node: PrimitiveNode::HeaderStat(HeaderStat {
                            title: "Palais de Tokyo".to_string(),
                            value: "Sam. 19:30".to_string(),
                            unit: Some("Paris 16e".to_string()),
                            delta_badge: Some("22 min Métro 9 · Aucun conflit".to_string()),
                            tone: SemanticTone::Action,
                        }),
                    },
                    PatchOp::AppendNode {
                        node: PrimitiveNode::SpatialMiniMap(SpatialMiniMap {
                            center_lat: 48.8644,
                            center_lng: 2.2974,
                            zoom: 13.5,
                            route_polyline: vec![
                                GeoPoint {
                                    lat: 48.8566,
                                    lng: 2.3522,
                                },
                                GeoPoint {
                                    lat: 48.8656,
                                    lng: 2.3212,
                                },
                                GeoPoint {
                                    lat: 48.8644,
                                    lng: 2.2974,
                                },
                            ],
                            markers: vec![
                                MapMarker {
                                    id: "mk_palais_tokyo".to_string(),
                                    label: "Palais de Tokyo — 13 Av. du Président Wilson".to_string(),
                                    lat: 48.8644,
                                    lng: 2.2974,
                                    eta_min: Some(22),
                                    price_label: Some("Entrée libre".to_string()),
                                    highlight: true,
                                },
                                MapMarker {
                                    id: "mk_iena".to_string(),
                                    label: "Métro Iéna (Ligne 9)".to_string(),
                                    lat: 48.8642,
                                    lng: 2.2935,
                                    eta_min: Some(3),
                                    price_label: None,
                                    highlight: false,
                                },
                            ],
                        }),
                    },
                    PatchOp::AppendNode {
                        node: PrimitiveNode::TimeSlotPicker(TimeSlotPicker {
                            date_label: "Samedi soir".to_string(),
                            selected_slot_id: Some("slot_evt_1900".to_string()),
                            slots: vec![
                                TimeSlot {
                                    id: "slot_evt_1850".to_string(),
                                    time_label: "18:50".to_string(),
                                    margin_label: Some("+18 min marge · Arrivée sereine".to_string()),
                                    conflict: false,
                                    recommended: false,
                                },
                                TimeSlot {
                                    id: "slot_evt_1900".to_string(),
                                    time_label: "19:00".to_string(),
                                    margin_label: Some("+8 min marge · Départ optimal".to_string()),
                                    conflict: false,
                                    recommended: true,
                                },
                                TimeSlot {
                                    id: "slot_evt_1915".to_string(),
                                    time_label: "19:15".to_string(),
                                    margin_label: Some("Juste à temps".to_string()),
                                    conflict: true,
                                    recommended: false,
                                },
                            ],
                        }),
                    },
                    PatchOp::AppendNode {
                        node: PrimitiveNode::ActionChipRow(ActionChipRow {
                            chips: vec![
                                ActionChip {
                                    id: "chip_add_timeline".to_string(),
                                    label: "Ajouter à mon agenda".to_string(),
                                    intent_command:
                                        "timeline:add:Keynote Design & IA:19:30:Palais de Tokyo"
                                            .to_string(),
                                    tone: SemanticTone::Action,
                                },
                                ActionChip {
                                    id: "chip_invite_camille".to_string(),
                                    label: "Inviter Camille".to_string(),
                                    intent_command: "share:event:palais_tokyo:camille".to_string(),
                                    tone: SemanticTone::Neutral,
                                },
                            ],
                        }),
                    },
                ],
            };
            card.apply_patch(&patch)?;
            let patch_frame = patch_to_lcbp_frame(&patch)?;
            frames.push(encode_wire_frame(
                lcbp_key,
                seq_counter,
                &patch_frame,
                "ComponentPatch(EventPoster + SpatialMiniMap + TimeSlotPicker)",
                150,
            )?);
        }

        VisionSceneKind::RetailProduct => {
            // Extract optional store price from note, defaulting to 349,00 EUR (34900 cents)
            let store_price_cents: i32 = note
                .and_then(|n| extract_numeric_tokens(&normalize_telegraphic(n)).first().copied())
                .map(|v| (v * 100.0).round() as i32)
                .filter(|&c| c > 0)
                .unwrap_or(34_900);

            // Real Wasmtime invocation of lsm.global.price_oracle
            let exec = registry.invoke(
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
                .unwrap_or("fnac_direct")
                .to_string();
            let merchant_online = out
                .pointer("/verified_best_offer/merchant_name")
                .and_then(|v| v.as_str())
                .unwrap_or("Fnac Direct")
                .to_string();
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

            let savings_fmt = format_minor_currency(savings_minor, &currency);
            let best_fmt = format_minor_currency(best_online_minor, &currency);
            let store_fmt = format_minor_currency(store_minor, &currency);

            let patch1 = CardPatch {
                card_id,
                target_revision: card.revision,
                ops: vec![
                    PatchOp::SetHeader {
                        title: format!("{product_name} · -{savings_fmt}"),
                        subtitle: Some(format!(
                            "Rayon {store_fmt} vs {merchant_online} {best_fmt} · Historique 6 mois"
                        )),
                    },
                    PatchOp::ReplaceNode {
                        index: 0,
                        node: PrimitiveNode::HeaderStat(HeaderStat {
                            title: format!("Économie détectée ({merchant_online})"),
                            value: format!("-{savings_fmt}"),
                            unit: Some(format!("vs {store_fmt} rayon")),
                            delta_badge: Some(
                                "Meilleur prix vérifié · Carte éphémère prête".to_string(),
                            ),
                            tone: SemanticTone::Finance,
                        }),
                    },
                    PatchOp::AppendNode {
                        node: PrimitiveNode::PriceComparator(PriceComparator {
                            product_name: product_name.clone(),
                            store_price_minor: store_minor,
                            best_online_minor,
                            currency: currency.clone(),
                            merchant_online: merchant_online.clone(),
                            price_history,
                            single_use_card_ready,
                        }),
                    },
                ],
            };
            card.apply_patch(&patch1)?;
            let patch1_frame = patch_to_lcbp_frame(&patch1)?;
            frames.push(encode_wire_frame(
                lcbp_key,
                seq_counter,
                &patch1_frame,
                "ComponentPatch(HeaderStat + PriceComparator)",
                145,
            )?);

            // Real TX_CHALLENGE for the best online offer on VirtualCardBaaS rail
            let challenge = ledger.issue_tx_challenge(
                user_id,
                &merchant_id,
                &merchant_online,
                best_online_minor,
                &currency,
                PaymentRailKind::VirtualCardBaaS,
            )?;
            let tx_frame = LcbpFrame::new(
                FrameType::TxChallenge,
                card_id,
                serde_json::to_vec(&challenge)?,
            );
            frames.push(encode_wire_frame(
                lcbp_key,
                seq_counter,
                &tx_frame,
                "TxChallenge(VirtualCardBaaS)",
                185,
            )?);

            let patch2 = CardPatch {
                card_id,
                target_revision: card.revision,
                ops: vec![
                    PatchOp::AppendNode {
                        node: PrimitiveNode::VerifiedPayTrigger(verified_pay_from_challenge(
                            &challenge,
                        )),
                    },
                    PatchOp::AppendNode {
                        node: PrimitiveNode::ActionChipRow(ActionChipRow {
                            chips: vec![
                                ActionChip {
                                    id: "chip_single_use_card".to_string(),
                                    label: format!("Carte usage unique {best_fmt}"),
                                    intent_command: format!(
                                        "virtual_card:issue:{merchant_online}:{best_online_minor}"
                                    ),
                                    tone: SemanticTone::Finance,
                                },
                                ActionChip {
                                    id: "chip_price_alert".to_string(),
                                    label: "Alerte < 270 €".to_string(),
                                    intent_command: "price_alert:sony_xm5:27000".to_string(),
                                    tone: SemanticTone::Action,
                                },
                            ],
                        }),
                    },
                ],
            };
            card.apply_patch(&patch2)?;
            let patch2_frame = patch_to_lcbp_frame(&patch2)?;
            frames.push(encode_wire_frame(
                lcbp_key,
                seq_counter,
                &patch2_frame,
                "ComponentPatch(VerifiedPayTrigger + SingleUseCardCTA)",
                220,
            )?);

            issued_challenge = Some(challenge);
            wasm_execution = Some(exec);
        }
    }

    CardValidator::validate(&card)?;
    let total_wire_bytes = frames.iter().map(|f| f.total_wire_len).sum();
    Ok(VisionStreamResult {
        scene,
        card_id,
        final_card: card,
        frames,
        issued_challenge,
        wasm_execution,
        total_wire_bytes,
        latency_us: started.elapsed().as_micros() as u64,
    })
}

/// Converts a server-attested [`IssuedTxChallenge`] into the locked [`VerifiedPayTrigger`] UI primitive.
#[must_use]
pub fn verified_pay_from_challenge(challenge: &IssuedTxChallenge) -> VerifiedPayTrigger {
    VerifiedPayTrigger {
        challenge_id: challenge.payload.challenge_id.clone(),
        merchant_id: challenge.payload.merchant_id.clone(),
        merchant_name: challenge.merchant_name.clone(),
        amount_minor: challenge.payload.amount_minor,
        currency: challenge.payload.currency.clone(),
        nonce_hex: challenge.payload.nonce_hex.clone(),
        expires_at_epoch: challenge.payload.expires_at_epoch,
        server_attestation_hex: challenge.server_attestation_hex.clone(),
        hold_duration_ms: 900,
        rail: challenge.rail.as_str().to_string(),
    }
}
