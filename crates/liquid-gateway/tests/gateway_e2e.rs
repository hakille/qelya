use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;

use futures_util::{SinkExt, StreamExt};
use lcbp_protocol::{decode_frame, encode_frame, inspect_frame_header, FrameType, LcbpFrame};
use liquid_crypto::{Ed25519SoftwareEnclave, HardwareSigner};
use liquid_gateway::{
    build_http_router, quic_exchange_frames, spawn_quic_server, AppState, AuditUndoResponse,
    AuthRegisterPasskeyResponse, AuthSessionResponse, AuthStatusResponse, AutonomyUpdateResponse,
    BootstrapResponse, DeleteNoteResponse, FxRatesResponse, GatewayConfig, HealthResponse,
    HistoryListResponse, IntentResponse, LedgerJournalResponse, LedgerTransferResponse,
    MarketsResponse, McpCallResponse, McpListResponse, McpRegisterResponse, McpToggleResponse,
    MutateResponse, NewsResponse, NoteMutationResponse, NotesListResponse, P2pChallengeResponse,
    PayExecuteResponse, PermissionResolveResponse, PersistedCardResponse,
    PersistedCardsListResponse, ProactiveActResponse, ProactivePulseUpdateResponse,
    ProactiveSnapshotResponse, RoutineMutationResponse, RoutineRunResponse, RoutinesListResponse,
    ShareResponse, SharedCardResponse, SingleUseCardResponse, SpendingAnalyticsResponse,
    StorageConfig, StreamIntentStageEvent, SubscriptionControlResponse, SubscriptionStatusDto,
    TimelineActionResponse, ToggleProjectResponse, UpdatePreferencesResponse, VisionResponse,
    WsRpcResponse, WsTelemetryEnvelope,
};
use liquid_primitives::{decode_card_ast, decode_patch_ast, CardValidator, PrimitiveNode};
use reqwest::StatusCode;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message as WsMessage;

async fn spawn_test_http_server(config: GatewayConfig) -> (SocketAddr, Arc<AppState>) {
    let state = Arc::new(AppState::new_demo(config).expect("init demo AppState"));
    let router = build_http_router(Arc::clone(&state));
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind ephemeral HTTP port");
    let addr = listener.local_addr().expect("query HTTP local_addr");
    tokio::spawn(async move {
        axum::serve(listener, router).await.expect("serve HTTP");
    });
    (addr, state)
}

#[tokio::test]
async fn full_rest_api_suite_dto_alignment_ed25519_and_idempotency() {
    let (addr, state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;
    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    // 1. GET /api/v1/health
    let health: HealthResponse = client
        .get(format!("{base}/api/v1/health"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health.status, "ok");
    assert_eq!(health.protocol, "LCBP v0.1");
    assert!(health.ledger_balanced);

    // 2. GET /api/v1/bootstrap — verify exact JSON field alignment with apps/liquid-os-web/src/lib/types.ts
    let boot_raw: serde_json::Value = client
        .get(format!("{base}/api/v1/bootstrap"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(boot_raw["session_key_hex"].as_str().unwrap().len() == 64);
    assert!(boot_raw["device_pubkey_hex"].as_str().unwrap().len() == 64);
    // Subscription status MUST serialize with `type` tag for frontend normalizeSubscriptionStatus
    assert_eq!(
        boot_raw["master_deck"]["vault_pay"]["subscriptions"][0]["status"]["type"],
        "active"
    );
    let boot: BootstrapResponse = serde_json::from_value(boot_raw).unwrap();
    assert_eq!(boot.master_deck.vault_pay.checking_minor, 184_250);
    assert_eq!(boot.master_deck.vault_pay.vault_reserved_minor, 55_810);
    assert_eq!(boot.master_deck.vault_pay.remaining_to_live_minor, 128_440);
    assert_eq!(boot.master_deck.vault_pay.subscriptions.len(), 5);
    assert_eq!(boot.lsm_services.len(), 3);
    // Unique merchant service_ids for React SVG keys
    let mut merchant_ids: Vec<&str> = boot
        .master_deck
        .spatial_radar
        .merchants
        .iter()
        .map(|m| m.service_id.as_str())
        .collect();
    let total_merchants = merchant_ids.len();
    merchant_ids.sort_unstable();
    merchant_ids.dedup();
    assert_eq!(merchant_ids.len(), total_merchants);

    // 3. POST /api/v1/intent — Tier 0 Reflex (< 250ms) + Mutate
    let t0 = Instant::now();
    let split_resp: IntentResponse = client
        .post(format!("{base}/api/v1/intent"))
        .json(&serde_json::json!({ "input": "split 48 3" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let split_elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert!(
        split_elapsed_ms < 250.0,
        "Tier 0 HTTP intent took {split_elapsed_ms:.2}ms"
    );
    assert_eq!(split_resp.lcbp_header.magic, "0x4C");
    assert_eq!(split_resp.lcbp_header.version, "0x01");
    assert_eq!(split_resp.lcbp_header.frame_type, "CARD_INIT");
    assert!(split_resp.lcbp_size_bytes > 0 && split_resp.json_size_bytes > 0);
    CardValidator::validate(&split_resp.card).unwrap();

    // 4. POST /api/v1/mutate — direct voice mutation ("en 4 parts")
    let mutate_resp: MutateResponse = client
        .post(format!("{base}/api/v1/mutate"))
        .json(&serde_json::json!({
            "card_id": split_resp.card.card_id,
            "voice_command": "en 4 parts",
            "current_card": split_resp.card,
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(mutate_resp.card.revision, split_resp.card.revision + 1);
    assert_eq!(mutate_resp.lcbp_header.frame_type, "COMPONENT_PATCH");
    let split_node = mutate_resp
        .card
        .nodes
        .iter()
        .find_map(|n| match n {
            PrimitiveNode::SplitAllocator(s) => Some(s),
            _ => None,
        })
        .expect("mutated card should still contain SplitAllocator");
    assert_eq!(split_node.participants.len(), 4);
    assert_eq!(
        split_node
            .participants
            .iter()
            .map(|p| p.share_minor)
            .sum::<i64>(),
        4_800
    );

    // 5. POST /api/v1/intent — Tier 1 Wasmtime LSM + real TX_CHALLENGE (< 250ms)
    let t1 = Instant::now();
    let dining_resp: IntentResponse = client
        .post(format!("{base}/api/v1/intent"))
        .json(&serde_json::json!({ "input": "resto 15e 5min" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let dining_elapsed_ms = t1.elapsed().as_secs_f64() * 1000.0;
    assert!(
        dining_elapsed_ms < 250.0,
        "Tier 1 Wasmtime HTTP intent took {dining_elapsed_ms:.2}ms"
    );
    let wasm = dining_resp
        .wasm_telemetry
        .as_ref()
        .expect("Tier 1 dining must include Wasmtime telemetry");
    assert!(wasm.fuel_consumed > 0);
    assert!(!wasm.egress_checks.is_empty());
    assert!(wasm
        .egress_checks
        .iter()
        .all(|c| c.starts_with("ALLOW ") || c.starts_with("DENY ")));

    let pay_trigger = dining_resp
        .card
        .nodes
        .iter()
        .find_map(|n| match n {
            PrimitiveNode::VerifiedPayTrigger(v) => Some(v.clone()),
            _ => None,
        })
        .expect("dining card must contain VerifiedPayTrigger");

    // 6. POST /api/v1/pay/execute — reject < 800ms hold duration
    let short_hold = client
        .post(format!("{base}/api/v1/pay/execute"))
        .json(&serde_json::json!({
            "challenge_id": pay_trigger.challenge_id,
            "idempotency_key": "idem-short-hold",
            "hold_duration_ms": 400,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(short_hold.status(), StatusCode::BAD_REQUEST);

    // 6b. POST /api/v1/pay/execute — reject forged Ed25519 signature (401)
    let forged = client
        .post(format!("{base}/api/v1/pay/execute"))
        .json(&serde_json::json!({
            "challenge_id": pay_trigger.challenge_id,
            "idempotency_key": "idem-forged",
            "hold_duration_ms": 850,
            "signature_hex": "00".repeat(64),
            "device_pubkey_hex": boot.device_pubkey_hex,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(forged.status(), StatusCode::UNAUTHORIZED);

    // 6c. POST /api/v1/pay/execute — browser demo mode (server signs exact challenge with registered enclave & verifies!)
    let pay_resp: PayExecuteResponse = client
        .post(format!("{base}/api/v1/pay/execute"))
        .json(&serde_json::json!({
            "challenge_id": pay_trigger.challenge_id,
            "idempotency_key": "idem-dining-001",
            "hold_duration_ms": 860,
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(pay_resp.receipt.challenge_id, pay_trigger.challenge_id);
    assert_eq!(pay_resp.receipt.amount_minor, pay_trigger.amount_minor);
    assert_eq!(pay_resp.receipt.signature_hex.len(), 128);
    assert_eq!(pay_resp.receipt.device_pubkey_hex, boot.device_pubkey_hex);
    assert_eq!(
        pay_resp.master_deck.vault_pay.remaining_to_live_minor,
        128_440 - pay_trigger.amount_minor
    );
    // Verify LCBP 0x05 CARD_CLOSE hex frame header
    let close_bytes = hex::decode(&pay_resp.lcbp_close_frame_hex).unwrap();
    let close_hdr = inspect_frame_header(&close_bytes).unwrap();
    assert_eq!(close_hdr.frame_type, FrameType::CardClose);
    assert_eq!(close_hdr.card_id, dining_resp.card.card_id);

    // 6d. Idempotency retry with identical key -> identical receipt, NO second debit!
    let retry_resp: PayExecuteResponse = client
        .post(format!("{base}/api/v1/pay/execute"))
        .json(&serde_json::json!({
            "challenge_id": pay_trigger.challenge_id,
            "idempotency_key": "idem-dining-001",
            "hold_duration_ms": 860,
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(retry_resp.receipt.receipt_id, pay_resp.receipt.receipt_id);
    assert_eq!(
        retry_resp.master_deck.vault_pay.remaining_to_live_minor,
        pay_resp.master_deck.vault_pay.remaining_to_live_minor
    );

    // 6e. Explicit client-signed Ed25519 payment using direct-pay intent
    let direct_pay: IntentResponse = client
        .post(format!("{base}/api/v1/intent"))
        .json(&serde_json::json!({ "input": "payer 12.50 boulangerie" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let direct_trigger = direct_pay
        .card
        .nodes
        .iter()
        .find_map(|n| match n {
            PrimitiveNode::VerifiedPayTrigger(v) => Some(v.clone()),
            _ => None,
        })
        .unwrap();
    let stored_chg = state
        .pending_challenges
        .read()
        .get(&direct_trigger.challenge_id)
        .unwrap()
        .issued
        .clone();
    // Sign with the same registered enclave seed on the "client" side
    let client_enclave = Ed25519SoftwareEnclave::from_seed("enclave-liquid-demo-01", [0x4C; 32]);
    let client_sig = client_enclave
        .sign_payment_challenge(&stored_chg.payload)
        .unwrap();
    let explicit_resp: PayExecuteResponse = client
        .post(format!("{base}/api/v1/pay/execute"))
        .json(&serde_json::json!({
            "challenge_id": direct_trigger.challenge_id,
            "idempotency_key": "idem-client-signed-001",
            "hold_duration_ms": 900,
            "signature_hex": client_sig,
            "device_pubkey_hex": client_enclave.public_key_hex(),
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(explicit_resp.receipt.amount_minor, 1_250);

    // 7. POST /api/v1/vision — retail_product (Wasmtime + progressive LCBP frames)
    let vision_resp: VisionResponse = client
        .post(format!("{base}/api/v1/vision"))
        .json(&serde_json::json!({ "scene": "retail_product", "image_note": "Sony WH-1000XM5" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(vision_resp.frames.len() >= 2);
    assert_eq!(vision_resp.frames[0].frame_type, "CARD_INIT");
    assert!(vision_resp
        .card
        .nodes
        .iter()
        .any(|n| matches!(n, PrimitiveNode::PriceComparator(_))));
    assert!(vision_resp.wasm_telemetry.unwrap().fuel_consumed > 0);

    // 8. POST /api/v1/subscriptions/{id}/control — freeze, cap, reactivate
    let frozen: SubscriptionControlResponse = client
        .post(format!("{base}/api/v1/subscriptions/sub_netflix/control"))
        .json(&serde_json::json!({ "status": "frozen" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(&frozen.subscription.status).unwrap()["type"],
        "frozen"
    );

    let capped: SubscriptionControlResponse = client
        .post(format!("{base}/api/v1/subscriptions/sub_adobe/control"))
        .json(&serde_json::json!({ "status": "capped", "limit_minor": 2000 }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let cap_json = serde_json::to_value(&capped.subscription.status).unwrap();
    assert_eq!(cap_json["type"], "capped");
    assert_eq!(cap_json["limit_minor"], 2000);

    // 9. POST /api/v1/virtual-cards/single-use — verify `masked_pan` field matches VirtualCardModal.tsx
    let vcard_raw: serde_json::Value = client
        .post(format!("{base}/api/v1/virtual-cards/single-use"))
        .json(&serde_json::json!({
            "merchant_name": "BackMarket",
            "exact_amount_minor": 29900,
            "currency": "EUR",
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(vcard_raw["virtual_card"]["masked_pan"]
        .as_str()
        .unwrap()
        .starts_with("4532"));
    let vcard: SingleUseCardResponse = serde_json::from_value(vcard_raw).unwrap();
    assert_eq!(vcard.virtual_card.exact_amount_minor, 29_900);
    assert_eq!(vcard.virtual_card.status, "active");

    // 10. POST /api/v1/timeline/action — notify_contact, shift_15m, add_event
    let notify: TimelineActionResponse = client
        .post(format!("{base}/api/v1/timeline/action"))
        .json(&serde_json::json!({
            "event_id": "evt_tgv_lyon",
            "action": "notify_contact",
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(notify
        .living_timeline
        .events
        .iter()
        .any(|e| e.id == "evt_tgv_lyon" && e.corrective_action.is_some()));

    let shifted: TimelineActionResponse = client
        .post(format!("{base}/api/v1/timeline/action"))
        .json(&serde_json::json!({
            "event_id": "evt_tgv_lyon",
            "action": "shift_15m",
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(shifted
        .living_timeline
        .events
        .iter()
        .any(|e| e.id == "evt_tgv_lyon" && e.time_label == "18:15"));

    let added: TimelineActionResponse = client
        .post(format!("{base}/api/v1/timeline/action"))
        .json(&serde_json::json!({
            "event_id": "evt-keynote",
            "action": "add_event",
            "event_payload": {
                "title": "Keynote Liquid Architecture",
                "time_label": "19:00",
                "location": "Station F • Paris 13e"
            }
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(added
        .living_timeline
        .events
        .iter()
        .any(|e| e.title == "Keynote Liquid Architecture"));

    // 11. POST /api/v1/projects/{id}/toggle
    let toggled: ToggleProjectResponse = client
        .post(format!("{base}/api/v1/projects/proj_studio_design/toggle"))
        .json(&serde_json::json!({}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(toggled
        .execution_deck
        .projects
        .iter()
        .any(|p| p.project_id == "proj_studio_design" && p.completed));

    // 12. POST /api/v1/share & GET /api/v1/share/{id}
    let shared: ShareResponse = client
        .post(format!("{base}/api/v1/share"))
        .json(&serde_json::json!({ "card": mutate_resp.card }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(shared.share_url.starts_with("/card/"));

    let fetched: SharedCardResponse = client
        .get(format!("{base}/api/v1/share/{}", shared.share_id))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(fetched.card, mutate_resp.card);

    let missing = client
        .get(format!("{base}/api/v1/share/crd_nonexistent"))
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);

    // 13. GET /api/v1/ledger/journal — prove zero accounting drift after all settlements
    let journal: LedgerJournalResponse = client
        .get(format!("{base}/api/v1/ledger/journal"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(journal.trial_balance.is_balanced);
    assert_eq!(journal.trial_balance.global_drift_minor, 0);
    assert!(journal.entries.len() >= 9);
}

#[tokio::test]
async fn live_binary_websocket_lcbp_streams_authentic_aead_frames() {
    let (addr, state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;

    let session_key = *state.router.lcbp_key();
    let ws_url = format!("ws://{addr}/ws/lcbp");
    let (mut ws, _) = tokio_tungstenite::connect_async(&ws_url)
        .await
        .expect("connect /ws/lcbp");

    // 1. Receive initial welcome binary LCBP v0.1 frame + companion telemetry JSON.
    let first_bin = match ws.next().await.unwrap().unwrap() {
        WsMessage::Binary(b) => b.to_vec(),
        other => panic!("expected Binary welcome frame, got {other:?}"),
    };
    let first_txt: WsTelemetryEnvelope = match ws.next().await.unwrap().unwrap() {
        WsMessage::Text(t) => serde_json::from_str(&t).unwrap(),
        other => panic!("expected Text welcome telemetry, got {other:?}"),
    };
    assert_eq!(first_txt.kind, "welcome");
    let decoded_welcome = decode_frame(&session_key, first_txt.frame_seq, &first_bin)
        .expect("ChaCha20-Poly1305 AEAD verification of welcome binary frame");
    assert_eq!(decoded_welcome.frame_type, FrameType::CardInit);
    let welcome_card = decode_card_ast(&decoded_welcome.payload).unwrap();
    CardValidator::validate(&welcome_card).unwrap();

    // 2. Send intent command over WS -> verify real binary LCBP frame + latency < 250ms!
    let started = Instant::now();
    ws.send(WsMessage::Text(
        serde_json::json!({ "type": "intent", "input": "resto 15e 5min" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();

    let mut received_card = None;
    let mut binary_frames_verified = 0usize;
    while received_card.is_none() {
        let bin = match ws.next().await.unwrap().unwrap() {
            WsMessage::Binary(b) => b.to_vec(),
            other => panic!("expected Binary intent LCBP frame, got {other:?}"),
        };
        let env: WsTelemetryEnvelope = match ws.next().await.unwrap().unwrap() {
            WsMessage::Text(t) => serde_json::from_str(&t).unwrap(),
            other => panic!("expected Text companion telemetry, got {other:?}"),
        };
        // Cryptographically verify ChaCha20-Poly1305 AuthTag on the raw binary WS bytes!
        let decoded = decode_frame(&session_key, env.frame_seq, &bin)
            .expect("WS binary frame MUST authenticate cleanly via ChaCha20-Poly1305");
        if decoded.frame_type == FrameType::CardInit {
            let ast_card = decode_card_ast(&decoded.payload).unwrap();
            CardValidator::validate(&ast_card).unwrap();
        }
        binary_frames_verified += 1;
        if let Some(card) = env.card {
            received_card = Some(card);
        }
    }
    let ws_elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert!(
        ws_elapsed_ms < 250.0,
        "WS intent -> LCBP binary exceeded 250ms: {ws_elapsed_ms:.2}ms"
    );
    assert!(binary_frames_verified >= 1);
    CardValidator::validate(&received_card.unwrap()).unwrap();

    // 3. Send Tier 2 Vision command over WS -> verify progressive CardInit + ComponentPatch + TxChallenge binary stream!
    ws.send(WsMessage::Text(
        serde_json::json!({ "type": "vision", "scene": "invoice" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();

    let mut reconstructed = None;
    let mut vision_done = false;
    let mut vision_frames = 0usize;
    while !vision_done {
        let bin = match ws.next().await.unwrap().unwrap() {
            WsMessage::Binary(b) => b.to_vec(),
            other => panic!("expected Binary vision LCBP frame, got {other:?}"),
        };
        let env: WsTelemetryEnvelope = match ws.next().await.unwrap().unwrap() {
            WsMessage::Text(t) => serde_json::from_str(&t).unwrap(),
            other => panic!("expected Text vision telemetry, got {other:?}"),
        };
        let decoded = decode_frame(&session_key, env.frame_seq, &bin)
            .expect("Vision WS binary frame MUST authenticate cleanly");
        match decoded.frame_type {
            FrameType::CardInit => {
                reconstructed = Some(decode_card_ast(&decoded.payload).unwrap());
            }
            FrameType::ComponentPatch => {
                let patch = decode_patch_ast(&decoded.payload).unwrap();
                reconstructed
                    .as_mut()
                    .unwrap()
                    .apply_patch(&patch)
                    .unwrap();
            }
            _ => {}
        }
        vision_frames += 1;
        if let Some(final_card) = env.card {
            assert_eq!(reconstructed.as_ref().unwrap(), &final_card);
            vision_done = true;
        }
    }
    assert!(vision_frames >= 2);
}

#[tokio::test]
async fn live_quinn_quic_e2e_streams_authentic_lcbp_v01_frames_under_250ms() {
    let state = Arc::new(
        AppState::new_demo(GatewayConfig {
            http_port: 0,
            quic_port: 0,
            ..GatewayConfig::default()
        })
        .unwrap(),
    );
    let session_key = *state.router.lcbp_key();

    let quic = spawn_quic_server(Arc::clone(&state), "127.0.0.1:0".parse().unwrap())
        .expect("spawn Quinn QUIC server");

    // 1. JSON telegraphic intent over QUIC -> verify authentic LCBP v0.1 binary frame & < 250ms latency
    let t0 = Instant::now();
    let req_bytes = serde_json::to_vec(&serde_json::json!({
        "type": "intent",
        "input": "resto 15e 5min"
    }))
    .unwrap();
    let frames = quic_exchange_frames(quic.local_addr, &quic.cert_der, &req_bytes)
        .await
        .expect("QUIC intent exchange");
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

    assert!(
        elapsed_ms < 250.0,
        "QUIC Tier 1 intent exceeded 250ms: {elapsed_ms:.2}ms"
    );
    assert!(!frames.is_empty());

    let mut saw_card_init = false;
    for (frame_seq, wire_bytes) in &frames {
        assert_eq!(wire_bytes[0], 0x4C);
        assert_eq!(wire_bytes[1], 0x01);
        let decoded = decode_frame(&session_key, *frame_seq, wire_bytes)
            .expect("QUIC LCBP frame MUST verify with ChaCha20-Poly1305 AEAD");
        if decoded.frame_type == FrameType::CardInit {
            let card = decode_card_ast(&decoded.payload).unwrap();
            CardValidator::validate(&card).unwrap();
            assert!(card
                .nodes
                .iter()
                .any(|n| matches!(n, PrimitiveNode::VerifiedPayTrigger(_))));
            saw_card_init = true;
        }
    }
    assert!(saw_card_init);

    // 2. Client-encrypted LCBP ACTION_BIND frame sent over QUIC -> server decodes & returns LCBP CardInit!
    let action_frame = LcbpFrame {
        frame_type: FrameType::ActionBind,
        card_id: 4242,
        payload: b"split 64.50 4".to_vec(),
    };
    let action_seq: u32 = 77;
    let encoded_action = encode_frame(&session_key, action_seq, &action_frame).unwrap();
    let mut quic_lcbp_req = Vec::with_capacity(4 + encoded_action.len());
    quic_lcbp_req.extend_from_slice(&action_seq.to_be_bytes());
    quic_lcbp_req.extend_from_slice(&encoded_action);

    let split_frames = quic_exchange_frames(quic.local_addr, &quic.cert_der, &quic_lcbp_req)
        .await
        .expect("QUIC encrypted ACTION_BIND exchange");
    assert_eq!(split_frames.len(), 1);
    let (seq, wire) = &split_frames[0];
    let decoded = decode_frame(&session_key, *seq, wire).unwrap();
    assert_eq!(decoded.frame_type, FrameType::CardInit);
    let split_card = decode_card_ast(&decoded.payload).unwrap();
    CardValidator::validate(&split_card).unwrap();
    assert!(split_card
        .nodes
        .iter()
        .any(|n| matches!(n, PrimitiveNode::SplitAllocator(_))));

    quic.shutdown();
}

#[tokio::test]
async fn rate_limiter_enforces_token_bucket_per_client() {
    let (addr, _) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        rate_limit_capacity: 2.0,
        rate_limit_refill_per_sec: 0.0,
        ..GatewayConfig::default()
    })
    .await;
    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    for _ in 0..2 {
        let res = client
            .get(format!("{base}/api/v1/bootstrap"))
            .header("x-client-id", "burst-client")
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
    }

    let throttled = client
        .get(format!("{base}/api/v1/bootstrap"))
        .header("x-client-id", "burst-client")
        .send()
        .await
        .unwrap();
    assert_eq!(throttled.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn unified_spa_static_serving_and_viral_card_route_fallback() {
    let (addr, state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;

    // Ensure auto-discovery resolved apps/liquid-os-web/dist when compiled
    assert!(
        state.config.static_dir.is_some(),
        "apps/liquid-os-web/dist should be auto-discovered"
    );

    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    // 1. Root `/` serves SPA index.html
    let root = client.get(format!("{base}/")).send().await.unwrap();
    assert_eq!(root.status(), StatusCode::OK);
    let root_html = root.text().await.unwrap();
    assert!(root_html.contains("<!doctype html>") || root_html.contains("<!DOCTYPE html>"));
    assert!(root_html.contains("Qelya"));

    // 2. Viral `/card/crd_demo123` deep link falls back cleanly to SPA index.html
    let viral = client
        .get(format!("{base}/card/crd_demo123"))
        .send()
        .await
        .unwrap();
    assert_eq!(viral.status(), StatusCode::OK);
    let viral_html = viral.text().await.unwrap();
    assert!(viral_html.contains("Qelya"));

    // 3. `/api/v1/*` routes keep strict priority over SPA fallback
    let health: HealthResponse = client
        .get(format!("{base}/api/v1/health"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health.status, "ok");

    let missing_share = client
        .get(format!("{base}/api/v1/share/does_not_exist"))
        .send()
        .await
        .unwrap();
    assert_eq!(missing_share.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn consumer_product_endpoints_and_intents_e2e() {
    let (addr, state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;
    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    // 1. POST /api/v1/preferences — update encrypted preferences & verify zero plaintext at rest
    let pref_resp: UpdatePreferencesResponse = client
        .post(format!("{base}/api/v1/preferences"))
        .json(&serde_json::json!({
            "dietary": ["végétarien", "sans-gluten"],
            "lunch_budget_minor": 2200,
            "monthly_budget_minor": 180000,
            "home_address": "22 Rue des Francs-Bourgeois, Paris 4e",
            "work_address": "Atelier République, Paris 11e",
            "frequent_contacts": ["Camille", "Léo", "Sofia", "Nadia"]
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(pref_resp.user_preferences.lunch_budget_minor, 2_200);
    assert_eq!(pref_resp.user_preferences.monthly_budget_minor, 180_000);
    assert_eq!(
        pref_resp.user_preferences.home_address,
        "22 Rue des Francs-Bourgeois, Paris 4e"
    );
    assert_eq!(
        pref_resp.user_preferences.frequent_contacts,
        vec!["Camille", "Léo", "Sofia", "Nadia"]
    );
    // Verify encrypted at rest in SQLite
    let raw_rows = state.memory_store.raw_encrypted_rows("usr_demo").unwrap();
    for row in &raw_rows {
        assert!(!row
            .blob
            .ciphertext_hex
            .to_lowercase()
            .contains(&hex::encode("Francs-Bourgeois")));
    }

    // 2. POST /api/v1/projects/add
    let add_proj: ToggleProjectResponse = client
        .post(format!("{base}/api/v1/projects/add"))
        .json(&serde_json::json!({
            "title": "Déménagement Lyon",
            "category": "Perso",
            "next_action": "Comparer 3 devis déménageurs",
            "due_hint": "Mai"
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(add_proj.execution_deck.projects.len(), 5);
    assert!(add_proj
        .execution_deck
        .projects
        .iter()
        .any(|p| p.title == "Déménagement Lyon"));

    // 3. New consumer intents via POST /api/v1/intent
    // 3a. Bilan du Jour (`ma journée`)
    let bilan: IntentResponse = client
        .post(format!("{base}/api/v1/intent"))
        .json(&serde_json::json!({ "input": "ma journée" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    CardValidator::validate(&bilan.card).unwrap();
    assert!(bilan
        .card
        .nodes
        .iter()
        .any(|n| matches!(n, PrimitiveNode::ProjectMicroAction(_))));

    // 3b. Ajout Rapide Agenda (`dentiste 16h30`)
    let rdv: IntentResponse = client
        .post(format!("{base}/api/v1/intent"))
        .json(&serde_json::json!({ "input": "dentiste 16h30" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    CardValidator::validate(&rdv.card).unwrap();
    assert!(rdv
        .card
        .nodes
        .iter()
        .any(|n| matches!(n, PrimitiveNode::TimeSlotPicker(_))));

    // 3c. Transfert P2P intent (`envoyer 25 camille`)
    let p2p_intent: IntentResponse = client
        .post(format!("{base}/api/v1/intent"))
        .json(&serde_json::json!({ "input": "envoyer 25 camille" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    CardValidator::validate(&p2p_intent.card).unwrap();
    let p2p_intent_trigger = p2p_intent
        .card
        .nodes
        .iter()
        .find_map(|n| match n {
            PrimitiveNode::VerifiedPayTrigger(v) => Some(v.clone()),
            _ => None,
        })
        .expect("P2P intent must return VerifiedPayTrigger");
    assert_eq!(p2p_intent_trigger.merchant_name, "Camille");
    assert_eq!(p2p_intent_trigger.amount_minor, 2_500);
    assert_eq!(p2p_intent_trigger.rail, "Transfert instantané");

    // 4. POST /api/v1/pay/p2p -> real 800ms+ Ed25519 settlement via POST /api/v1/pay/execute
    let p2p_resp: P2pChallengeResponse = client
        .post(format!("{base}/api/v1/pay/p2p"))
        .json(&serde_json::json!({
            "recipient_name": "Camille",
            "amount_minor": 2500,
            "memo": "Part déjeuner Marais"
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(p2p_resp.lcbp_header.frame_type, "CARD_INIT");
    CardValidator::validate(&p2p_resp.card).unwrap();

    let settled: PayExecuteResponse = client
        .post(format!("{base}/api/v1/pay/execute"))
        .json(&serde_json::json!({
            "challenge_id": p2p_resp.challenge_id,
            "idempotency_key": "idem-p2p-rest-001",
            "hold_duration_ms": 880
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(settled.receipt.merchant_name, "Camille");
    assert_eq!(settled.receipt.amount_minor, 2_500);
    assert_eq!(
        settled.master_deck.vault_pay.remaining_to_live_minor,
        128_440 - 2_500
    );
}

/// Helper: send JSON request and collect any preceding Binary LCBP frames until Text RPC reply.
async fn ws_rpc<S>(
    ws: &mut S,
    payload: serde_json::Value,
) -> (Vec<Vec<u8>>, WsRpcResponse<serde_json::Value>)
where
    S: SinkExt<WsMessage>
        + StreamExt<Item = Result<WsMessage, tokio_tungstenite::tungstenite::Error>>
        + Unpin,
    <S as futures_util::Sink<WsMessage>>::Error: std::fmt::Debug,
{
    ws.send(WsMessage::Text(payload.to_string().into()))
        .await
        .unwrap();
    let mut bins = Vec::new();
    loop {
        match ws.next().await.unwrap().unwrap() {
            WsMessage::Binary(b) => bins.push(b.to_vec()),
            WsMessage::Text(t) => {
                let resp: WsRpcResponse<serde_json::Value> = serde_json::from_str(&t).unwrap();
                return (bins, resp);
            }
            other => panic!("unexpected WS message: {other:?}"),
        }
    }
}

#[tokio::test]
async fn multiplexed_ws_rpc_all_actions_and_error_resilience() {
    let (addr, _state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;

    let ws_url = format!("ws://{addr}/ws/lcbp");
    let (mut ws, _) = tokio_tungstenite::connect_async(&ws_url)
        .await
        .expect("connect /ws/lcbp");

    // Consume initial welcome Binary + Text frame.
    let _welcome_bin = ws.next().await.unwrap().unwrap();
    let _welcome_txt = ws.next().await.unwrap().unwrap();

    // 1. bootstrap
    let (bins, boot_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({ "req_id": "r-boot", "type": "bootstrap" }),
    )
    .await;
    assert!(bins.is_empty());
    assert_eq!(boot_rpc.req_id.as_deref(), Some("r-boot"));
    assert_eq!(boot_rpc.kind, "bootstrap");
    assert!(boot_rpc.ok);
    let boot: BootstrapResponse = serde_json::from_value(boot_rpc.data.unwrap()).unwrap();
    assert_eq!(boot.master_deck.vault_pay.remaining_to_live_minor, 128_440);

    // 2. intent (Binary LCBP + RPC IntentResponse)
    let (bins, intent_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({ "req_id": "r-intent", "type": "intent", "input": "split 60 3" }),
    )
    .await;
    assert!(!bins.is_empty());
    assert_eq!(inspect_frame_header(&bins[0]).unwrap().frame_type, FrameType::CardInit);
    assert_eq!(intent_rpc.req_id.as_deref(), Some("r-intent"));
    assert_eq!(intent_rpc.kind, "intent");
    assert!(intent_rpc.ok);
    let split_resp: IntentResponse = serde_json::from_value(intent_rpc.data.unwrap()).unwrap();

    // 3. mutate (Binary COMPONENT_PATCH + RPC MutateResponse)
    let (bins, mut_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "r-mut",
            "type": "mutate",
            "card_id": split_resp.card.card_id,
            "voice_command": "en 4 parts",
            "current_card": split_resp.card
        }),
    )
    .await;
    assert_eq!(bins.len(), 1);
    assert_eq!(
        inspect_frame_header(&bins[0]).unwrap().frame_type,
        FrameType::ComponentPatch
    );
    assert!(mut_rpc.ok);
    let mut_resp: MutateResponse = serde_json::from_value(mut_rpc.data.unwrap()).unwrap();
    assert_eq!(mut_resp.card.revision, split_resp.card.revision + 1);

    // 4. vision (Multi-frame Binary LCBP + RPC VisionResponse)
    let (bins, vis_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({ "req_id": "r-vis", "type": "vision", "scene": "foreign_menu" }),
    )
    .await;
    assert!(bins.len() >= 2);
    assert_eq!(inspect_frame_header(&bins[0]).unwrap().frame_type, FrameType::CardInit);
    assert!(vis_rpc.ok);
    let vis_resp: VisionResponse = serde_json::from_value(vis_rpc.data.unwrap()).unwrap();
    CardValidator::validate(&vis_resp.card).unwrap();

    // 5. p2p_challenge (Binary CardInit + TxChallenge + RPC P2pChallengeResponse)
    let (bins, p2p_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "r-p2p",
            "type": "p2p_challenge",
            "recipient_name": "Léo",
            "amount_minor": 1950,
            "memo": "Cinéma"
        }),
    )
    .await;
    assert_eq!(bins.len(), 2);
    assert_eq!(inspect_frame_header(&bins[0]).unwrap().frame_type, FrameType::CardInit);
    assert_eq!(
        inspect_frame_header(&bins[1]).unwrap().frame_type,
        FrameType::TxChallenge
    );
    assert!(p2p_rpc.ok);
    let p2p_resp: P2pChallengeResponse = serde_json::from_value(p2p_rpc.data.unwrap()).unwrap();

    // 6. pay_execute error (hold < 800ms) -> MUST return ok:false WITHOUT closing the socket!
    let (bins, err_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "r-pay-err",
            "type": "pay_execute",
            "challenge_id": p2p_resp.challenge_id,
            "idempotency_key": "ws-idem-short",
            "hold_duration_ms": 300
        }),
    )
    .await;
    assert!(bins.is_empty());
    assert_eq!(err_rpc.req_id.as_deref(), Some("r-pay-err"));
    assert_eq!(err_rpc.kind, "pay_execute");
    assert!(!err_rpc.ok);
    assert!(err_rpc.error.is_some());

    // 7. pay_execute success on SAME socket -> Binary CARD_CLOSE + real Ed25519 settlement!
    let (bins, pay_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "r-pay-ok",
            "type": "pay_execute",
            "challenge_id": p2p_resp.challenge_id,
            "idempotency_key": "ws-idem-p2p-001",
            "hold_duration_ms": 900
        }),
    )
    .await;
    assert_eq!(bins.len(), 1);
    assert_eq!(
        inspect_frame_header(&bins[0]).unwrap().frame_type,
        FrameType::CardClose
    );
    assert!(pay_rpc.ok);
    let pay_resp: PayExecuteResponse = serde_json::from_value(pay_rpc.data.unwrap()).unwrap();
    assert_eq!(pay_resp.receipt.merchant_name, "Léo");
    assert_eq!(pay_resp.receipt.amount_minor, 1_950);
    assert_eq!(
        pay_resp.master_deck.vault_pay.remaining_to_live_minor,
        128_440 - 1_950
    );

    // 8. subscription_control
    let (_, sub_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "r-sub",
            "type": "subscription_control",
            "subscription_id": "sub_netflix",
            "status": "capped",
            "limit_minor": 1500
        }),
    )
    .await;
    assert!(sub_rpc.ok);
    let sub_resp: SubscriptionControlResponse =
        serde_json::from_value(sub_rpc.data.unwrap()).unwrap();
    assert_eq!(
        serde_json::to_value(&sub_resp.subscription.status).unwrap()["type"],
        "capped"
    );

    // 9. single_use_card
    let (_, vcard_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "r-vcard",
            "type": "single_use_card",
            "merchant_name": "Fnac Direct",
            "exact_amount_minor": 27900,
            "currency": "EUR"
        }),
    )
    .await;
    assert!(vcard_rpc.ok);
    let vcard_resp: SingleUseCardResponse =
        serde_json::from_value(vcard_rpc.data.unwrap()).unwrap();
    assert_eq!(vcard_resp.virtual_card.exact_amount_minor, 27_900);

    // 10. timeline_action
    let (_, tl_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "r-tl",
            "type": "timeline_action",
            "event_id": "evt_new",
            "action": "add_event",
            "event_payload": { "title": "Dentiste", "time_label": "16:30", "location": "Paris 4e" }
        }),
    )
    .await;
    assert!(tl_rpc.ok);
    let tl_resp: TimelineActionResponse = serde_json::from_value(tl_rpc.data.unwrap()).unwrap();
    assert!(tl_resp
        .living_timeline
        .events
        .iter()
        .any(|e| e.title == "Dentiste" && e.time_label == "16:30"));

    // 11. project_add & project_toggle
    let (_, padd_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "r-padd",
            "type": "project_add",
            "title": "Cours de Japonais",
            "category": "Perso",
            "next_action": "Réviser hiragana 20 min",
            "due_hint": "Ce weekend"
        }),
    )
    .await;
    assert!(padd_rpc.ok);
    let padd_resp: ToggleProjectResponse = serde_json::from_value(padd_rpc.data.unwrap()).unwrap();
    let new_proj_id = padd_resp
        .execution_deck
        .projects
        .iter()
        .find(|p| p.title == "Cours de Japonais")
        .unwrap()
        .project_id
        .clone();

    let (_, ptog_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "r-ptog",
            "type": "project_toggle",
            "project_id": new_proj_id
        }),
    )
    .await;
    assert!(ptog_rpc.ok);
    let ptog_resp: ToggleProjectResponse = serde_json::from_value(ptog_rpc.data.unwrap()).unwrap();
    assert!(ptog_resp
        .execution_deck
        .projects
        .iter()
        .any(|p| p.project_id == new_proj_id && p.completed));

    // 12. update_preferences
    let (_, pref_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "r-pref",
            "type": "update_preferences",
            "lunch_budget_minor": 2000,
            "frequent_contacts": ["Camille", "Léo", "Sofia"]
        }),
    )
    .await;
    assert!(pref_rpc.ok);
    let pref_resp: UpdatePreferencesResponse =
        serde_json::from_value(pref_rpc.data.unwrap()).unwrap();
    assert_eq!(pref_resp.user_preferences.lunch_budget_minor, 2_000);

    // 13. share & get_share
    let (_, share_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({ "req_id": "r-share", "type": "share", "card": mut_resp.card }),
    )
    .await;
    assert!(share_rpc.ok);
    let share_resp: ShareResponse = serde_json::from_value(share_rpc.data.unwrap()).unwrap();

    let (_, get_share_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({ "req_id": "r-get-share", "type": "get_share", "share_id": share_resp.share_id }),
    )
    .await;
    assert!(get_share_rpc.ok);
    let fetched_share: SharedCardResponse =
        serde_json::from_value(get_share_rpc.data.unwrap()).unwrap();
    assert_eq!(fetched_share.card, mut_resp.card);

    // 14. Invalid command JSON -> returns ok:false with preserved req_id without closing socket
    let (_, bad_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({ "req_id": "r-bad", "type": "unknown_action" }),
    )
    .await;
    assert_eq!(bad_rpc.req_id.as_deref(), Some("r-bad"));
    assert!(!bad_rpc.ok);

    // 15. ledger_journal on SAME socket proves socket stayed alive & trial balance has 0 drift
    let (_, ledger_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({ "req_id": "r-ledger", "type": "ledger_journal" }),
    )
    .await;
    assert!(ledger_rpc.ok);
    let journal: LedgerJournalResponse =
        serde_json::from_value(ledger_rpc.data.unwrap()).unwrap();
    assert!(journal.trial_balance.is_balanced);
    assert_eq!(journal.trial_balance.global_drift_minor, 0);
}

#[tokio::test]
async fn ws_rpc_auth_mcp_proactive_autonomy_and_generative_intents_e2e() {
    let (addr, _state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;

    let ws_url = format!("ws://{addr}/ws/lcbp");
    let (mut ws, _) = tokio_tungstenite::connect_async(&ws_url)
        .await
        .expect("connect to /ws/lcbp");

    // Drain welcome binary + JSON telemetry frames
    let _welcome_bin = ws.next().await.unwrap().unwrap();
    let _welcome_txt = ws.next().await.unwrap().unwrap();

    // 1. Enriched Bootstrap over /ws/lcbp
    let (_, boot_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({ "req_id": "u-boot", "type": "bootstrap" }),
    )
    .await;
    assert!(boot_rpc.ok);
    let boot: BootstrapResponse = serde_json::from_value(boot_rpc.data.unwrap()).unwrap();
    assert!(boot.auth_profile.authenticated);
    assert_eq!(
        boot.auth_profile.user.as_ref().unwrap().email,
        "alex@qelya.app"
    );
    assert_eq!(boot.auth_profile.passkeys.len(), 2);
    assert_eq!(boot.mcp_servers.len(), 6);
    assert_eq!(boot.proactive_pulses.len(), 4);
    assert_eq!(boot.proactive_goals.len(), 3);

    // 2. Auth flow over /ws/lcbp: status -> login -> passkey_login -> register_passkey -> region -> logout -> passkey re-login
    let (_, login_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "u-login",
            "type": "auth_login",
            "email": "alex@qelya.app",
            "password": "Liquid2026!",
            "device_label": "Pixel 10 Pro"
        }),
    )
    .await;
    assert!(login_rpc.ok);
    let login_resp: AuthSessionResponse = serde_json::from_value(login_rpc.data.unwrap()).unwrap();
    assert_eq!(login_resp.auth.tokens.token_type, "Bearer");

    let (_, pk_login_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "u-pk-login",
            "type": "auth_passkey_login",
            "email": "alex@qelya.app"
        }),
    )
    .await;
    assert!(pk_login_rpc.ok);
    let pk_login: AuthSessionResponse =
        serde_json::from_value(pk_login_rpc.data.unwrap()).unwrap();
    assert_eq!(pk_login.auth.session.auth_method, "passkey");

    let (_, reg_pk_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "u-reg-pk",
            "type": "auth_register_passkey",
            "device_name": "YubiKey 5C NFC"
        }),
    )
    .await;
    assert!(reg_pk_rpc.ok);
    let reg_pk: AuthRegisterPasskeyResponse =
        serde_json::from_value(reg_pk_rpc.data.unwrap()).unwrap();
    assert_eq!(reg_pk.passkey.device_name, "YubiKey 5C NFC");
    assert_eq!(reg_pk.status.passkeys.len(), 3);

    let (_, region_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "u-region",
            "type": "auth_region",
            "region": "ap-northeast-tokyo"
        }),
    )
    .await;
    assert!(region_rpc.ok);
    let region_status: AuthStatusResponse =
        serde_json::from_value(region_rpc.data.unwrap()).unwrap();
    assert_eq!(
        region_status.user.as_ref().unwrap().data_region,
        "ap-northeast-tokyo"
    );
    assert_eq!(region_status.user.as_ref().unwrap().currency, "JPY");

    let (_, logout_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({ "req_id": "u-logout", "type": "auth_logout" }),
    )
    .await;
    assert!(logout_rpc.ok);
    let logged_out: AuthStatusResponse = serde_json::from_value(logout_rpc.data.unwrap()).unwrap();
    assert!(!logged_out.authenticated);

    // Re-authenticate with Passkey
    let (_, relogin_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({ "req_id": "u-relogin", "type": "auth_passkey_login" }),
    )
    .await;
    assert!(relogin_rpc.ok);

    // 3. MCP Hub over /ws/lcbp: list -> toggle Spotify ON -> register custom -> call tool -> CardSchema + binary LCBP frame
    let (_, mcp_list_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({ "req_id": "u-mcp-list", "type": "mcp_list" }),
    )
    .await;
    assert!(mcp_list_rpc.ok);
    let mcp_list: McpListResponse = serde_json::from_value(mcp_list_rpc.data.unwrap()).unwrap();
    assert_eq!(mcp_list.servers.len(), 6);
    assert_eq!(mcp_list.connected_count, 5);

    let (_, mcp_tog_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "u-mcp-tog",
            "type": "mcp_toggle",
            "server_id": "mcp.media.spotify",
            "connected": true
        }),
    )
    .await;
    assert!(mcp_tog_rpc.ok);
    let mcp_tog: McpToggleResponse = serde_json::from_value(mcp_tog_rpc.data.unwrap()).unwrap();
    assert!(mcp_tog.server.connected);

    let (_, mcp_reg_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "u-mcp-reg",
            "type": "mcp_register",
            "name": "Notion Perso",
            "endpoint_url": "https://mcp.notion.example/rpc",
            "category": "Productivité"
        }),
    )
    .await;
    assert!(mcp_reg_rpc.ok);
    let mcp_reg: McpRegisterResponse = serde_json::from_value(mcp_reg_rpc.data.unwrap()).unwrap();
    assert_eq!(mcp_reg.servers.len(), 7);

    let (mcp_bins, mcp_call_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "u-mcp-call",
            "type": "mcp_call",
            "server_id": "mcp.media.spotify",
            "tool_name": "get_focus_playlists"
        }),
    )
    .await;
    assert!(mcp_call_rpc.ok);
    assert_eq!(mcp_bins.len(), 1, "mcp_call must stream binary LCBP frame");
    let mcp_call: McpCallResponse = serde_json::from_value(mcp_call_rpc.data.unwrap()).unwrap();
    assert_eq!(mcp_call.lcbp_header.frame_type, "CARD_INIT");
    CardValidator::validate(&mcp_call.card).unwrap();
    assert!(mcp_call
        .card
        .nodes
        .iter()
        .any(|n| matches!(n, PrimitiveNode::FilteredList(_))));

    // 4. Proactive Sentinel -> PermissionGateCard -> Approve -> Live Ledger Cap -> Audit Undo!
    let (act_bins, act_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "u-act-adobe",
            "type": "proactive_act",
            "pulse_id": "pulse_adobe_hike"
        }),
    )
    .await;
    assert!(act_rpc.ok);
    assert_eq!(act_bins.len(), 1, "PermissionGateCard must stream LCBP frame");
    let act_resp: ProactiveActResponse = serde_json::from_value(act_rpc.data.unwrap()).unwrap();
    let perm_card = act_resp.card.expect("PermissionGateCard emitted");
    CardValidator::validate(&perm_card).unwrap();
    let request_id = perm_card
        .nodes
        .iter()
        .find_map(|n| match n {
            PrimitiveNode::PermissionGateCard(p) => Some(p.request_id.clone()),
            _ => None,
        })
        .expect("PermissionGateCard node present");

    let (res_bins, res_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "u-perm-approve",
            "type": "permission_resolve",
            "request_id": request_id,
            "decision": "approve_always_domain"
        }),
    )
    .await;
    assert!(res_rpc.ok);
    assert_eq!(res_bins.len(), 1);
    let perm_res: PermissionResolveResponse =
        serde_json::from_value(res_rpc.data.unwrap()).unwrap();
    assert!(perm_res.resolution.executed);
    let effect = perm_res
        .executed_side_effect
        .expect("executed_side_effect must be present");
    assert_eq!(effect, "Carte virtuelle Adobe Creative Cloud plafonnée à 23,99 €");
    assert!(!effect.contains("sub_adobe"));
    // Verify live SQLite ledger actually capped `sub_adobe` at 2399!
    let adobe_sub = perm_res
        .master_deck
        .vault_pay
        .subscriptions
        .iter()
        .find(|s| s.id == "sub_adobe")
        .unwrap();
    assert_eq!(
        adobe_sub.status,
        SubscriptionStatusDto::Capped { limit_minor: 2_399 }
    );

    // Undo the AI action via `audit_undo` -> verifies rollback restores `sub_adobe` to Active!
    let audit_id = perm_res.resolution.audit_entry.audit_id;
    let (_, undo_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "u-undo",
            "type": "audit_undo",
            "audit_id": audit_id
        }),
    )
    .await;
    assert!(undo_rpc.ok);
    let undo_resp: AuditUndoResponse = serde_json::from_value(undo_rpc.data.unwrap()).unwrap();
    assert!(undo_resp.audit_entry.rolled_back);
    let adobe_restored = undo_resp
        .master_deck
        .vault_pay
        .subscriptions
        .iter()
        .find(|s| s.id == "sub_adobe")
        .unwrap();
    assert_eq!(adobe_restored.status, SubscriptionStatusDto::Active);

    // Autonomy level update + Snooze + Dismiss
    let (_, auto_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "u-auto",
            "type": "autonomy_update",
            "domain": "messages",
            "level": 2
        }),
    )
    .await;
    assert!(auto_rpc.ok);
    let _auto_resp: AutonomyUpdateResponse =
        serde_json::from_value(auto_rpc.data.unwrap()).unwrap();

    let (_, snooze_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "u-snooze",
            "type": "proactive_snooze",
            "pulse_id": "pulse_flight_af274"
        }),
    )
    .await;
    assert!(snooze_rpc.ok);
    let _snooze: ProactivePulseUpdateResponse =
        serde_json::from_value(snooze_rpc.data.unwrap()).unwrap();

    let (_, dismiss_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "u-dismiss",
            "type": "proactive_dismiss",
            "pulse_id": "pulse_camille_emails"
        }),
    )
    .await;
    assert!(dismiss_rpc.ok);

    // 5. Generative Consumer Intents over /ws/lcbp: Weather, Calculator, Quiz, Knowledge Search
    for (req_id, query, expected_kind) in [
        ("u-weather", "météo tokyo", "weather"),
        ("u-calc", "crédit 250000 sur 20 ans à 3.5%", "calc"),
        ("u-calc2", "(1250 * 1.2) / 3", "calc"),
        ("u-quiz", "quiz histoire", "quiz"),
        ("u-guided", "choisir un cadeau", "quiz"),
        ("u-know1", "champs-élysées", "knowledge"),
        ("u-know2", "qui est emmanuel macron ?", "knowledge"),
    ] {
        let (bins, rpc) = ws_rpc(
            &mut ws,
            serde_json::json!({
                "req_id": req_id,
                "type": "intent",
                "input": query
            }),
        )
        .await;
        assert!(rpc.ok, "intent '{query}' failed: {:?}", rpc.error);
        assert!(!bins.is_empty());
        let resp: IntentResponse = serde_json::from_value(rpc.data.unwrap()).unwrap();
        CardValidator::validate(&resp.card).unwrap();
        match expected_kind {
            "weather" => assert!(resp
                .card
                .nodes
                .iter()
                .any(|n| matches!(n, PrimitiveNode::WeatherWidget(_)))),
            "calc" => assert!(resp
                .card
                .nodes
                .iter()
                .any(|n| matches!(n, PrimitiveNode::CalculatorCard(_)))),
            "quiz" => assert!(resp
                .card
                .nodes
                .iter()
                .any(|n| matches!(n, PrimitiveNode::QuizCard(_)))),
            "knowledge" => {
                assert!(resp
                    .card
                    .nodes
                    .iter()
                    .any(|n| matches!(n, PrimitiveNode::KnowledgeCard(_))));
                assert!(resp
                    .card
                    .nodes
                    .iter()
                    .any(|n| matches!(n, PrimitiveNode::DataTable(_))));
            }
            _ => unreachable!(),
        }
    }
}

#[tokio::test]
async fn rest_api_auth_mcp_and_proactive_endpoints_e2e() {
    let (addr, _state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;
    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    // 1. Auth REST: wrong password -> 401; register new user -> 200; auth status -> 200
    let bad_login = client
        .post(format!("{base}/api/v1/auth/login"))
        .json(&serde_json::json!({
            "email": "alex@qelya.app",
            "password": "WrongPassword!"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_login.status(), StatusCode::UNAUTHORIZED);

    let reg: AuthSessionResponse = client
        .post(format!("{base}/api/v1/auth/register"))
        .json(&serde_json::json!({
            "email": "maya@qelya.app",
            "password": "Sovereign#2026!",
            "display_name": "Maya Diallo",
            "region": "af-west-dakar"
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(reg.auth.user.data_region, "af-west-dakar");
    assert_eq!(reg.auth.user.currency, "XOF");

    let status: AuthStatusResponse = client
        .get(format!("{base}/api/v1/auth/status"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(status.authenticated);
    assert_eq!(status.user.unwrap().email, "maya@qelya.app");

    // 2. MCP REST: calling disconnected Spotify -> 409; toggle ON -> call -> 200 CardSchema
    let disc = client
        .post(format!("{base}/api/v1/mcp/call"))
        .json(&serde_json::json!({
            "server_id": "mcp.media.spotify",
            "tool_name": "get_focus_playlists"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(disc.status(), StatusCode::CONFLICT);

    let _tog: McpToggleResponse = client
        .post(format!("{base}/api/v1/mcp/toggle"))
        .json(&serde_json::json!({
            "server_id": "mcp.media.spotify",
            "connected": true
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();

    let call: McpCallResponse = client
        .post(format!("{base}/api/v1/mcp/call"))
        .json(&serde_json::json!({
            "server_id": "mcp.weather.global",
            "tool_name": "get_forecast",
            "arguments": { "city": "Dakar" }
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    CardValidator::validate(&call.card).unwrap();

    // 3. Proactive REST: snapshot -> act on rain (auto-executes at AutoSafe)
    let snap: ProactiveSnapshotResponse = client
        .get(format!("{base}/api/v1/proactive/snapshot"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(snap.proactive_pulses.len(), 4);

    let act: ProactiveActResponse = client
        .post(format!("{base}/api/v1/proactive/act"))
        .json(&serde_json::json!({ "pulse_id": "pulse_rain_1815" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(act.snapshot.ai_audit_log.len(), 1);
    assert_eq!(act.snapshot.proactive_routines.len(), 4);
}

#[tokio::test]
async fn routines_rest_and_ws_rpc_with_autonomy_gate_and_friendly_merchant_toast() {
    let (addr, _state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;
    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    // 1. Bootstrap & Proactive Snapshot both expose the 4 seeded routines
    let boot: BootstrapResponse = client
        .get(format!("{base}/api/v1/bootstrap"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(boot.proactive_routines.len(), 4);
    assert_eq!(boot.proactive_routines[0].routine_id, "routine_morning_brief");
    assert_eq!(boot.proactive_routines[1].routine_id, "routine_sub_shield");
    assert_eq!(boot.proactive_routines[2].routine_id, "routine_transit_guard");
    assert_eq!(boot.proactive_routines[3].routine_id, "routine_travel_mode");
    assert!(!boot.proactive_routines[3].enabled);

    // 2. REST /api/v1/routines/{list,toggle,create,run}
    let list_rest: RoutinesListResponse = client
        .get(format!("{base}/api/v1/routines/list"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(list_rest.routines.len(), 4);

    let toggled_rest: RoutineMutationResponse = client
        .post(format!("{base}/api/v1/routines/toggle"))
        .json(&serde_json::json!({
            "routine_id": "routine_travel_mode",
            "enabled": true
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(toggled_rest.routine.enabled);

    let created_rest: RoutineMutationResponse = client
        .post(format!("{base}/api/v1/routines/create"))
        .json(&serde_json::json!({
            "title": "Alerte Devises Japon",
            "trigger_label": "Si EUR/JPY > 165",
            "action_summary": "Prépare un change de 300 € sans frais sur VaultPay",
            "domain": "finances"
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(created_rest.routines.len(), 5);
    assert_eq!(created_rest.routine.title, "Alerte Devises Japon");

    // 3. Multiplexed WS RPC: routines_list, routine_toggle, routine_create, routine_run
    let ws_url = format!("ws://{addr}/ws/lcbp");
    let (mut ws, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();
    // Drain welcome binary + text frames
    let _ = ws.next().await;
    let _ = ws.next().await;

    let (_, ws_list_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({ "req_id": "r-list", "type": "routines_list" }),
    )
    .await;
    assert!(ws_list_rpc.ok);
    let ws_list: RoutinesListResponse = serde_json::from_value(ws_list_rpc.data.unwrap()).unwrap();
    assert_eq!(ws_list.routines.len(), 5);

    let (_, ws_toggle_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "r-toggle",
            "type": "routine_toggle",
            "routine_id": "routine_travel_mode",
            "enabled": false
        }),
    )
    .await;
    assert!(ws_toggle_rpc.ok);
    let ws_toggled: RoutineMutationResponse =
        serde_json::from_value(ws_toggle_rpc.data.unwrap()).unwrap();
    assert!(!ws_toggled.routine.enabled);

    // Run `routine_morning_brief` (Proactive=AutoSafe, Low risk) -> AutoExecuted + emits briefing Card + LCBP binary frame!
    let (brief_bins, brief_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "r-run-brief",
            "type": "routine_run",
            "routine_id": "routine_morning_brief"
        }),
    )
    .await;
    assert!(brief_rpc.ok);
    assert_eq!(brief_bins.len(), 1, "routine_morning_brief must emit LCBP binary frame");
    let brief_run: RoutineRunResponse = serde_json::from_value(brief_rpc.data.unwrap()).unwrap();
    assert_eq!(brief_run.routine.runs_count, 13);
    assert!(brief_run.routine.last_run_label.is_some());
    assert!(brief_run.card.is_some());
    assert!(brief_run.lcbp_frame_hex.is_some());
    CardValidator::validate(brief_run.card.as_ref().unwrap()).unwrap();

    // Run `routine_sub_shield` (Finances=AskEveryTime, Moderate risk) -> PermissionGateCard!
    let (shield_bins, shield_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "r-run-shield",
            "type": "routine_run",
            "routine_id": "routine_sub_shield"
        }),
    )
    .await;
    assert!(shield_rpc.ok);
    assert_eq!(shield_bins.len(), 1);
    let shield_run: RoutineRunResponse = serde_json::from_value(shield_rpc.data.unwrap()).unwrap();
    assert_eq!(shield_run.routine.runs_count, 6);
    let perm_card = shield_run.card.expect("PermissionGateCard emitted for Finances routine");
    let request_id = perm_card
        .nodes
        .iter()
        .find_map(|n| match n {
            PrimitiveNode::PermissionGateCard(p) => Some(p.request_id.clone()),
            _ => None,
        })
        .expect("PermissionGateCard node present");

    // Approve the Finances routine permission -> verify friendly merchant name with ZERO raw `sub_adobe`!
    let (_, perm_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "r-perm-ok",
            "type": "permission_resolve",
            "request_id": request_id,
            "decision": "approve_once"
        }),
    )
    .await;
    assert!(perm_rpc.ok);
    let perm_res: PermissionResolveResponse = serde_json::from_value(perm_rpc.data.unwrap()).unwrap();
    let effect = perm_res
        .executed_side_effect
        .expect("executed_side_effect present");
    assert_eq!(effect, "Carte virtuelle Adobe Creative Cloud plafonnée à 23,99 €");
    assert!(!effect.contains("sub_adobe"));
}

#[tokio::test]
async fn recent_card_history_ring_buffer_and_expanded_wiki_routing_e2e() {
    let (addr, _state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;
    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    // Generate 10 distinct cards (including all 6 newly expanded Wiki entities!) to verify ring buffer caps at 8.
    let queries = [
        "Paris",
        "Dakar",
        "New York",
        "Apple",
        "Bitcoin & Finance",
        "Histoire de France",
        "split 48 3",
        "15% de 240",
        "quiz histoire",
        "Tokyo",
    ];

    for q in &queries {
        let resp: IntentResponse = client
            .post(format!("{base}/api/v1/intent"))
            .json(&serde_json::json!({ "input": q }))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        CardValidator::validate(&resp.card).unwrap();
    }

    // Verify GET /api/v1/history returns exactly 8 cards (newest first: Tokyo at index 0, Paris & Dakar evicted).
    let hist_rest: HistoryListResponse = client
        .get(format!("{base}/api/v1/history"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(hist_rest.count, 8);
    assert_eq!(hist_rest.recent_cards.len(), 8);
    assert!(hist_rest.recent_cards[0].title.contains("Tokyo"));

    // Verify WS RPC `history_list` returns the exact same 8-card ring buffer.
    let ws_url = format!("ws://{addr}/ws/lcbp");
    let (mut ws, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();
    let _ = ws.next().await;
    let _ = ws.next().await;

    let (_, hist_ws_rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({ "req_id": "h-list", "type": "history_list" }),
    )
    .await;
    assert!(hist_ws_rpc.ok);
    let hist_ws: HistoryListResponse = serde_json::from_value(hist_ws_rpc.data.unwrap()).unwrap();
    assert_eq!(hist_ws.count, 8);
    assert_eq!(hist_ws.recent_cards[0].card_id, hist_rest.recent_cards[0].card_id);
}

#[tokio::test]
async fn v05_health_metrics_security_headers_and_ws_lcbp_roundtrip() {
    let (addr, state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;
    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    // 1. GET /api/v1/health verifies v0.5.0 metadata, subsystems, and security headers
    let health_res = client.get(format!("{base}/api/v1/health")).send().await.unwrap();
    assert_eq!(health_res.status(), StatusCode::OK);
    assert_eq!(
        health_res.headers().get("x-content-type-options").unwrap(),
        "nosniff"
    );
    assert_eq!(
        health_res.headers().get("referrer-policy").unwrap(),
        "strict-origin-when-cross-origin"
    );
    assert!(health_res.headers().contains_key("permissions-policy"));
    assert!(health_res.headers().contains_key("x-ratelimit-remaining"));

    let health: HealthResponse = health_res.json().await.unwrap();
    assert_eq!(health.version, "0.7.0");
    assert_eq!(health.llm_provider, "local_engine");
    assert!(health.ledger_balanced);
    assert!(health.active_sessions >= 1);
    assert_eq!(health.storage_backend, "in_memory");
    assert_eq!(health.subsystems.ledger, "ok");
    assert_eq!(health.subsystems.storage, "ok");

    // 2. Open a binary WebSocket connection and verify LCBP frame round-trip + live active_ws_connections gauge
    let ws_url = format!("ws://{addr}/ws/lcbp");
    let (mut ws, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();
    let welcome_bin = ws.next().await.unwrap().unwrap();
    let welcome_bytes = match welcome_bin {
        WsMessage::Binary(b) => b.to_vec(),
        other => panic!("expected binary LCBP welcome frame, got {other:?}"),
    };
    let welcome_hdr = inspect_frame_header(&welcome_bytes).unwrap();
    assert_eq!(welcome_hdr.frame_type, FrameType::CardInit);
    let _welcome_json = ws.next().await.unwrap().unwrap();

    // Send intent over WS and verify binary LCBP decode round-trip
    let session_key_bytes = hex::decode(state.session_key_hex()).unwrap();
    let session_key: [u8; 32] = session_key_bytes.try_into().unwrap();
    let (frames, rpc) = ws_rpc(
        &mut ws,
        serde_json::json!({
            "req_id": "v05-tip",
            "type": "intent",
            "input": "pourboire 15% sur 80€ à 4 personnes"
        }),
    )
    .await;
    assert!(rpc.ok);
    assert_eq!(frames.len(), 1);
    let decoded = decode_frame(&session_key, 1, &frames[0]).unwrap();
    assert_eq!(decoded.frame_type, FrameType::CardInit);
    let decoded_card = decode_card_ast(&decoded.payload).unwrap();
    CardValidator::validate(&decoded_card).unwrap();

    // Trigger a proactive routine so proactive_routines_executed increments
    let _ = client
        .post(format!("{base}/api/v1/routines/run"))
        .json(&serde_json::json!({ "routine_id": "routine_morning_brief" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();

    // 3. Scrape /api/v1/metrics while WS is open -> active_ws_connections must be 1
    let metrics_res = client
        .get(format!("{base}/api/v1/metrics"))
        .send()
        .await
        .unwrap();
    assert_eq!(metrics_res.status(), StatusCode::OK);
    let ct = metrics_res
        .headers()
        .get("content-type")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(ct.starts_with("text/plain"));
    let body = metrics_res.text().await.unwrap();
    assert!(body.contains("requests_total "));
    assert!(body.contains("active_ws_connections 1"));
    assert!(body.contains("cards_generated_total "));
    assert!(body.contains("ledger_transfers_total "));
    assert!(body.contains("proactive_routines_executed 1"));

    // Close WS and confirm active_ws_connections drops back to 0
    ws.close(None).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    let body_after = client
        .get(format!("{base}/api/v1/metrics"))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(body_after.contains("active_ws_connections 0"));
}

#[tokio::test]
async fn v05_signed_ledger_transfer_spending_analytics_cards_persistence_and_fx() {
    let (addr, _) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;
    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    // 1. Baseline spending analytics before transfer
    let before: SpendingAnalyticsResponse = client
        .get(format!("{base}/api/v1/analytics/spending"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(before.daily_series.len(), 7);
    assert_eq!(before.daily_series[6].day_label, "Auj.");
    assert!(!before.categories.is_empty());
    assert_eq!(before.remaining_to_live_minor, 128_440);

    // 2. Reject invalid transfers (zero amount, empty recipient, insufficient funds)
    let bad_zero = client
        .post(format!("{base}/api/v1/ledger/transfer"))
        .json(&serde_json::json!({ "recipient_name": "Camille", "amount_minor": 0 }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_zero.status(), StatusCode::BAD_REQUEST);

    let bad_empty = client
        .post(format!("{base}/api/v1/ledger/transfer"))
        .json(&serde_json::json!({ "recipient_name": "   ", "amount_minor": 1000 }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_empty.status(), StatusCode::BAD_REQUEST);

    let bad_funds = client
        .post(format!("{base}/api/v1/ledger/transfer"))
        .json(&serde_json::json!({ "recipient_name": "Camille", "amount_minor": 9_999_999 }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_funds.status(), StatusCode::CONFLICT);

    // 3. Execute valid signed double-entry transfer
    let trf: LedgerTransferResponse = client
        .post(format!("{base}/api/v1/ledger/transfer"))
        .json(&serde_json::json!({
            "recipient_name": "Camille Laurent",
            "amount_minor": 2500,
            "currency": "EUR",
            "memo": "Dîner Saint-Germain"
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(trf.transfer_id.starts_with("trf_"));
    assert_eq!(trf.amount_minor, 2500);
    assert_eq!(trf.receipt_hash.len(), 64);
    assert_eq!(trf.signature_hex.len(), 128);
    assert_eq!(trf.device_pubkey_hex.len(), 64);
    assert!(trf.ledger_balanced);
    assert_eq!(trf.balances.checking_minor, 184_250 - 2_500);
    assert_eq!(trf.balances.remaining_to_live_minor, 128_440 - 2_500);

    // 4. Freeze a subscription and verify spending analytics recalculates live
    let _ = client
        .post(format!("{base}/api/v1/subscriptions/sub_netflix/control"))
        .json(&serde_json::json!({ "status": "frozen" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();

    let after: SpendingAnalyticsResponse = client
        .get(format!("{base}/api/v1/analytics/spending"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(after.daily_series[6].amount_minor, before.daily_series[6].amount_minor + 2_500);
    assert_eq!(after.total_7d_minor, before.total_7d_minor + 2_500);
    assert_eq!(after.remaining_to_live_minor, 128_440 - 2_500);
    assert!(after.frozen_subscriptions_monthly_minor > 0);
    assert!(after.active_subscriptions_monthly_minor < before.active_subscriptions_monthly_minor);

    // 5. Card persistence: intent auto-persists by numeric card_id AND POST /api/v1/cards persists crd_* share link
    let intent: IntentResponse = client
        .post(format!("{base}/api/v1/intent"))
        .json(&serde_json::json!({ "input": "500 eur en xof" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let hydrated_auto: PersistedCardResponse = client
        .get(format!("{base}/api/v1/cards/{}", intent.card.card_id))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(hydrated_auto.card.card_id, intent.card.card_id);
    assert_eq!(hydrated_auto.card.title, intent.card.title);

    let saved: PersistedCardResponse = client
        .post(format!("{base}/api/v1/cards"))
        .json(&serde_json::json!({
            "card": intent.card,
            "pinned": true,
            "source": "web_pin"
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(saved.id.starts_with("crd_"));
    assert!(saved.pinned);
    assert_eq!(saved.share_url, format!("/card/{}", saved.id));

    let hydrated_share: PersistedCardResponse = client
        .get(format!("{base}/api/v1/cards/{}", saved.id))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(hydrated_share.id, saved.id);
    assert_eq!(hydrated_share.card.card_id, intent.card.card_id);

    let listed: PersistedCardsListResponse = client
        .get(format!("{base}/api/v1/cards"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(listed.count >= 2);

    let missing = client
        .get(format!("{base}/api/v1/cards/nonexistent-card-id"))
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);

    // 6. Live / offline FX rates endpoint exposes all 7 currencies including BCEAO XOF peg
    let fx: FxRatesResponse = client
        .get(format!("{base}/api/v1/fx/rates"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(fx.base, "EUR");
    for code in ["EUR", "USD", "GBP", "CHF", "JPY", "XOF", "CAD"] {
        assert!(fx.rates.contains_key(code), "missing FX code {code}");
    }
    assert!((fx.rates["XOF"] - 655.957).abs() < 1e-6);
}

#[tokio::test]
async fn v05_sliding_window_rate_limit_headers_and_postgres_storage_hook() {
    let (addr, _) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        rate_limit_capacity: 3.0,
        rate_limit_refill_per_sec: 0.0,
        storage: StorageConfig {
            database_url: Some("postgres://qelya:secret@db:5432/qelya".to_string()),
            max_pool_connections: 16,
            card_ring_capacity: 16,
        },
        ..GatewayConfig::default()
    })
    .await;
    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    // Health reports PostgreSQL hook readiness without failing zero-config launch
    let health: HealthResponse = client
        .get(format!("{base}/api/v1/health"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health.storage_backend, "in_memory_postgres_ready");

    // 3 requests succeed with X-RateLimit-Remaining decrementing 2 -> 1 -> 0
    for expected_remaining in ["2", "1", "0"] {
        let res = client
            .get(format!("{base}/api/v1/fx/rates"))
            .header("x-client-id", "sliding-window-tester")
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(
            res.headers().get("x-ratelimit-remaining").unwrap(),
            expected_remaining
        );
        assert_eq!(res.headers().get("x-ratelimit-limit").unwrap(), "3");
        assert_eq!(res.headers().get("x-content-type-options").unwrap(), "nosniff");
    }

    // 4th request returns 429 Too Many Requests with security + Retry-After headers
    let throttled = client
        .get(format!("{base}/api/v1/fx/rates"))
        .header("x-client-id", "sliding-window-tester")
        .send()
        .await
        .unwrap();
    assert_eq!(throttled.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(throttled.headers().get("x-ratelimit-remaining").unwrap(), "0");
    assert!(throttled.headers().contains_key("retry-after"));
    assert_eq!(
        throttled.headers().get("x-content-type-options").unwrap(),
        "nosniff"
    );

    // Health probe remains 200 OK even when client API quota is exhausted
    let probe = client
        .get(format!("{base}/api/v1/health"))
        .header("x-client-id", "sliding-window-tester")
        .send()
        .await
        .unwrap();
    assert_eq!(probe.status(), StatusCode::OK);
}

#[tokio::test]
async fn v06_pure_intent_surface_directives_rest_and_ws_and_version() {
    let (addr, _state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;
    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    // 1. GET /api/v1/health reports version 0.7.0 and llm_provider
    let health: HealthResponse = client
        .get(format!("{base}/api/v1/health"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health.version, "0.7.0");
    assert_eq!(health.llm_provider, "local_engine");
    assert_eq!(health.status, "ok");

    // 2. REST POST /api/v1/intent verifies all 5 surface_directive values
    for (input, expected_directive) in [
        ("voir mon compte en banque", "bank"),
        ("mon solde", "bank"),
        ("mes abonnements", "bank"),
        ("dépenses", "bank"),
        ("mon agenda", "timeline"),
        ("mes rendez-vous", "timeline"),
        ("focus", "timeline"),
        ("mes projets", "projects"),
        ("mes tâches", "projects"),
        ("todo", "projects"),
        ("autour de moi", "nearby"),
        ("carte du quartier", "nearby"),
        ("café autour", "nearby"),
        ("efface l'écran", "clear"),
        ("ferme", "clear"),
        ("retour au calme", "clear"),
        ("accueil", "clear"),
    ] {
        let raw: serde_json::Value = client
            .post(format!("{base}/api/v1/intent"))
            .json(&serde_json::json!({ "input": input }))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(
            raw["surface_directive"].as_str(),
            Some(expected_directive),
            "REST /api/v1/intent for '{input}' must return surface_directive='{expected_directive}'"
        );
        let typed: IntentResponse = serde_json::from_value(raw).unwrap();
        assert_eq!(typed.surface_directive.as_deref(), Some(expected_directive));
        assert_eq!(typed.lcbp_header.frame_type, "CARD_INIT");
        CardValidator::validate(&typed.card).unwrap();
    }

    // 3. Generative cards MUST omit surface_directive (backward-compatible JSON & None)
    for gen_input in [
        "c'est quoi la météo",
        "envoyer 25€ à Camille",
        "(1250 * 1.2) / 3",
        "qui est emmanuel macron",
        "quiz histoire",
    ] {
        let raw: serde_json::Value = client
            .post(format!("{base}/api/v1/intent"))
            .json(&serde_json::json!({ "input": gen_input }))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(
            raw.get("surface_directive").is_none(),
            "generative intent '{gen_input}' must omit surface_directive from JSON payload"
        );
        let typed: IntentResponse = serde_json::from_value(raw).unwrap();
        assert_eq!(typed.surface_directive, None);
        CardValidator::validate(&typed.card).unwrap();
    }

    // 4. WebSocket RPC /ws/lcbp carries surface_directive cleanly alongside binary LCBP frames
    let ws_url = format!("ws://{addr}/ws/lcbp");
    let (mut ws, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();
    let _welcome_bin = ws.next().await.unwrap().unwrap();
    let _welcome_txt = ws.next().await.unwrap().unwrap();

    for (req_id, input, expected) in [
        ("v06-bank", "voir mon compte en banque", Some("bank")),
        ("v06-nearby", "autour de moi", Some("nearby")),
        ("v06-clear", "efface", Some("clear")),
        ("v06-weather", "c'est quoi la météo", None),
    ] {
        let (frames, rpc) = ws_rpc(
            &mut ws,
            serde_json::json!({
                "req_id": req_id,
                "type": "intent",
                "input": input
            }),
        )
        .await;
        assert!(rpc.ok, "WS intent '{input}' failed: {:?}", rpc.error);
        assert!(!frames.is_empty());
        let resp: IntentResponse = serde_json::from_value(rpc.data.unwrap()).unwrap();
        assert_eq!(resp.surface_directive.as_deref(), expected);
        CardValidator::validate(&resp.card).unwrap();
    }
}

#[tokio::test]
async fn v07_health_reports_version_0_7_0_and_llm_provider() {
    let (addr, _state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;
    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    let raw: serde_json::Value = client
        .get(format!("{base}/api/v1/health"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(raw["version"].as_str(), Some("0.7.0"));
    assert!(matches!(
        raw["llm_provider"].as_str(),
        Some("gemini" | "openai" | "local_engine")
    ));
    let typed: HealthResponse = serde_json::from_value(raw).unwrap();
    assert_eq!(typed.version, "0.7.0");
    assert!(typed.ledger_balanced);
}

#[tokio::test]
async fn v07_live_markets_and_news_endpoints_return_structured_snapshots() {
    let (addr, _state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;
    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    // GET /api/v1/markets
    let markets: MarketsResponse = client
        .get(format!("{base}/api/v1/markets"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(markets.assets.len(), 4);
    assert_eq!(markets.assets[0].symbol, "BTC");
    assert_eq!(markets.assets[1].symbol, "ETH");
    assert_eq!(markets.assets[2].symbol, "SOL");
    assert_eq!(markets.assets[3].symbol, "XAU");
    for asset in &markets.assets {
        assert!(asset.price_eur > 0.0 && asset.price_usd > 0.0);
        assert_eq!(asset.sparkline.len(), 7);
    }

    // GET /api/v1/news
    let news: NewsResponse = client
        .get(format!("{base}/api/v1/news"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(news.items.len() >= 4);
    assert!(!news.items[0].title.is_empty());
    assert!(!news.items[0].summary.is_empty());
}

#[tokio::test]
async fn v07_notes_crud_and_intent_auto_persistence_backed_by_qelya_store() {
    let (addr, _state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;
    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    // 1. GET /api/v1/notes returns seeded demo notes
    let list0: NotesListResponse = client
        .get(format!("{base}/api/v1/notes"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(list0.count, 2);

    // 2. POST /api/v1/notes creates a note
    let created: NoteMutationResponse = client
        .post(format!("{base}/api/v1/notes"))
        .json(&serde_json::json!({ "text": "Réserver restaurant vendredi", "pinned": true }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(created.note.text, "Réserver restaurant vendredi");
    assert!(created.note.pinned);
    assert_eq!(created.count, 3);

    // 3. PATCH /api/v1/notes/{id} updates text & done status
    let patched: NoteMutationResponse = client
        .patch(format!("{base}/api/v1/notes/{}", created.note.id))
        .json(&serde_json::json!({ "done": true, "text": "Restaurant réservé pour 20h" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(patched.note.done);
    assert_eq!(patched.note.text, "Restaurant réservé pour 20h");

    // 4. Intent `"note : acheter du café"` auto-persists in QelyaStore!
    let intent_note: IntentResponse = client
        .post(format!("{base}/api/v1/intent"))
        .json(&serde_json::json!({ "input": "note : acheter du café" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(intent_note.surface_directive.as_deref(), Some("notes"));
    let meta = intent_note
        .surface_meta
        .as_ref()
        .expect("note capture intent must return surface_meta");
    let captured_id = meta["created_note_id"].as_str().expect("created_note_id");
    assert_eq!(meta["created_note_text"].as_str(), Some("Acheter du café"));

    let list_after_intent: NotesListResponse = client
        .get(format!("{base}/api/v1/notes"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(list_after_intent.count, 4);
    assert!(list_after_intent
        .notes
        .iter()
        .any(|n| n.id == captured_id && n.text == "Acheter du café"));

    // 5. DELETE /api/v1/notes/{id} removes the note and 404s on missing ID
    let deleted: DeleteNoteResponse = client
        .delete(format!("{base}/api/v1/notes/{captured_id}"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(deleted.deleted_id, captured_id);
    assert_eq!(deleted.count, 3);

    let missing = client
        .delete(format!("{base}/api/v1/notes/note_does_not_exist"))
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn v07_sse_stream_intent_emits_all_four_progressive_stages_and_surface_directives() {
    let (addr, _state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;
    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    // 1. Empty input rejected with HTTP 400 before starting SSE stream
    let bad = client
        .post(format!("{base}/api/v1/stream/intent"))
        .json(&serde_json::json!({ "input": "   " }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

    // 2. Valid SSE stream returns text/event-stream and emits all 4 progressive stages
    let resp = client
        .post(format!("{base}/api/v1/stream/intent"))
        .json(&serde_json::json!({ "input": "minuteur 5 min" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();

    let content_type = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        content_type.contains("text/event-stream"),
        "expected text/event-stream, got '{content_type}'"
    );

    let body = resp.text().await.unwrap();
    let mut events = Vec::new();
    for line in body.lines() {
        if let Some(json_str) = line.strip_prefix("data:") {
            let trimmed = json_str.trim();
            if !trimmed.is_empty() {
                let evt: StreamIntentStageEvent = serde_json::from_str(trimmed).unwrap();
                events.push(evt);
            }
        }
    }

    let stages: Vec<&str> = events.iter().map(|e| e.stage.as_str()).collect();
    assert_eq!(
        stages,
        vec!["understanding", "live_data", "composing", "ready"]
    );
    let final_evt = events.last().unwrap();
    assert_eq!(final_evt.progress_pct, 100);
    let intent_resp = final_evt
        .response
        .as_ref()
        .expect("ready SSE stage must embed full IntentResponse");
    assert_eq!(intent_resp.surface_directive.as_deref(), Some("timer"));
    assert_eq!(
        intent_resp
            .surface_meta
            .as_ref()
            .and_then(|m| m["duration_seconds"].as_u64()),
        Some(300)
    );
    CardValidator::validate(&intent_resp.card).unwrap();
}

#[tokio::test]
async fn v07_rich_generative_templates_and_new_surfaces_e2e() {
    let (addr, _state) = spawn_test_http_server(GatewayConfig {
        http_port: 0,
        quic_port: 0,
        ..GatewayConfig::default()
    })
    .await;
    let base = format!("http://{addr}");
    let client = reqwest::Client::new();

    // New surface directives over REST
    for (input, expected_dir) in [
        ("pomodoro", "timer"),
        ("chrono", "timer"),
        ("cours du bitcoin", "markets"),
        ("marchés", "markets"),
        ("mes notes", "notes"),
    ] {
        let resp: IntentResponse = client
            .post(format!("{base}/api/v1/intent"))
            .json(&serde_json::json!({ "input": input }))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(resp.surface_directive.as_deref(), Some(expected_dir));
        CardValidator::validate(&resp.card).unwrap();
    }

    // Rich generative templates keep surface_directive omitted (`None`)
    for gen_input in [
        "actualités",
        "traduis merci en japonais",
        "voyage à Tokyo",
        "recette carbonara",
        "recette thiéboudienne",
    ] {
        let raw: serde_json::Value = client
            .post(format!("{base}/api/v1/intent"))
            .json(&serde_json::json!({ "input": gen_input }))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(
            raw.get("surface_directive").is_none(),
            "template '{gen_input}' must omit surface_directive"
        );
        let resp: IntentResponse = serde_json::from_value(raw).unwrap();
        CardValidator::validate(&resp.card).unwrap();
    }
}

