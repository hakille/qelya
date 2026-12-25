//! Multiplexed Binary + Real-Time RPC WebSocket handler (`/ws/lcbp`).
//!
//! Streams authentic ChaCha20-Poly1305 LCBP v0.1 binary frames alongside:
//! 1. **Multiplexed RPC envelopes** (`{ req_id?, kind, ok, data?, error? }`) for ALL Liquid OS
//!    actions over a single persistent WebSocket connection without closing on errors.
//! 2. **Backward-compatible legacy telemetry envelopes** (`WsTelemetryEnvelope`) when legacy
//!    `intent`, `vision`, `mutate`, or `ping` messages are sent without `req_id`.

use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::IntoResponse;
use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use tracing::{debug, warn};

use crate::dto::{
    AddProjectRequest, AuditUndoRequest, AuthLoginRequest, AuthLogoutRequest,
    AuthPasskeyLoginRequest, AuthRegionRequest, AuthRegisterPasskeyRequest, AuthRegisterRequest,
    AuthRevokeSessionRequest, AutonomyUpdateRequest, LcbpHeaderDto, McpCallRequest,
    McpRegisterRequest, McpToggleRequest, P2pChallengeRequest, PayExecuteRequest,
    PermissionResolveRequest, ProactivePulseIdRequest, ProactiveSnoozeRequest,
    RoutineCreateRequest, RoutineRunRequest, RoutineToggleRequest, SingleUseCardRequest,
    SubscriptionControlRequest, TimelineActionRequest, UpdatePreferencesRequest, WsClientCommand,
    WsClientEnvelope, WsRpcResponse, WsTelemetryEnvelope,
};
use crate::state::AppState;

/// Axum upgrade handler for `GET /ws/lcbp`.
pub async fn ws_lcbp_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_ws_connection(socket, state))
}

struct WsConnectionGuard {
    state: Arc<AppState>,
}

impl WsConnectionGuard {
    fn new(state: Arc<AppState>) -> Self {
        state.ws_connected();
        Self { state }
    }
}

impl Drop for WsConnectionGuard {
    fn drop(&mut self) {
        self.state.ws_disconnected();
    }
}

async fn handle_ws_connection(socket: WebSocket, state: Arc<AppState>) {
    let _ws_guard = WsConnectionGuard::new(Arc::clone(&state));
    let (mut sender, mut receiver) = socket.split();

    // Send initial Master Deck LivingTimeline LCBP v0.1 binary frame on connect
    // so clients immediately receive an authentic ChaCha20-Poly1305 binary wire frame.
    if let Ok((seq, wire_bytes, card)) = state.encode_master_timeline_init_frame() {
        let hex_wire = hex::encode(&wire_bytes);
        let json_size = serde_json::to_vec(&card).map(|v| v.len()).ok();
        if let Ok(header) = LcbpHeaderDto::from_wire_bytes(&wire_bytes) {
            if sender.send(Message::Binary(wire_bytes.into())).await.is_err() {
                return;
            }
            let welcome = WsTelemetryEnvelope {
                kind: "welcome".to_string(),
                frame_seq: seq,
                lcbp_frame_hex: hex_wire,
                lcbp_header: header,
                card: Some(card),
                patch: None,
                tier: Some("MasterDeck • LCBP v0.1".to_string()),
                latency_ms: Some(0.2),
                json_size_bytes: json_size,
                wasm_telemetry: None,
                stage_ms: None,
                surface_directive: None,
                surface_meta: None,
            };
            if let Ok(text) = serde_json::to_string(&welcome) {
                if sender.send(Message::Text(text.into())).await.is_err() {
                    return;
                }
            }
        }
    }

    while let Some(msg_result) = receiver.next().await {
        let msg = match msg_result {
            Ok(m) => m,
            Err(err) => {
                debug!("ws /ws/lcbp closed with error: {err}");
                break;
            }
        };

        match msg {
            Message::Text(text) => {
                let parsed: Result<WsClientEnvelope, _> = serde_json::from_str(&text);
                let envelope = match parsed {
                    Ok(env) => env,
                    Err(err) => {
                        let (fallback_req_id, fallback_kind) = extract_raw_req_meta(&text);
                        if send_rpc_err(
                            &mut sender,
                            fallback_req_id,
                            &fallback_kind,
                            &format!("invalid websocket command JSON: {err}"),
                        )
                        .await
                        .is_err()
                        {
                            return;
                        }
                        continue;
                    }
                };

                let req_id = envelope.req_id;
                let kind = envelope.command.kind_name();

                let keep_alive = match envelope.command {
                    WsClientCommand::Ping => {
                        if req_id.is_some() {
                            send_rpc_ok(
                                &mut sender,
                                req_id,
                                kind,
                                serde_json::json!({ "pong": true }),
                            )
                            .await
                            .is_ok()
                        } else {
                            sender
                                .send(Message::Text(r#"{"type":"pong"}"#.to_string().into()))
                                .await
                                .is_ok()
                        }
                    }

                    WsClientCommand::Bootstrap => match state.bootstrap() {
                        Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                        Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                            .await
                            .is_ok(),
                    },

                    WsClientCommand::Intent {
                        input,
                        active_card_id: _,
                    } => handle_intent_ws(&mut sender, &state, req_id, &input).await,

                    WsClientCommand::Mutate {
                        card_id,
                        voice_command,
                        current_card,
                    } => {
                        handle_mutate_ws(&mut sender, &state, req_id, card_id, &voice_command, current_card)
                            .await
                    }

                    WsClientCommand::Vision { scene, image_note } => {
                        handle_vision_ws(&mut sender, &state, req_id, &scene, image_note.as_deref())
                            .await
                    }

                    WsClientCommand::PayExecute {
                        challenge_id,
                        idempotency_key,
                        hold_duration_ms,
                        signature_hex,
                        device_pubkey_hex,
                        user_id,
                    } => {
                        let req = PayExecuteRequest {
                            challenge_id,
                            idempotency_key,
                            hold_duration_ms,
                            signature_hex,
                            device_pubkey_hex,
                            user_id,
                        };
                        match state.execute_payment_with_wire(req) {
                            Ok((close_frame_bytes, resp)) => {
                                if sender
                                    .send(Message::Binary(close_frame_bytes.into()))
                                    .await
                                    .is_err()
                                {
                                    false
                                } else {
                                    send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok()
                                }
                            }
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::P2pChallenge {
                        recipient_name,
                        amount_minor,
                        memo,
                    } => {
                        let req = P2pChallengeRequest {
                            recipient_name,
                            amount_minor,
                            memo,
                        };
                        match state.create_p2p_challenge(req) {
                            Ok((router_res, resp)) => {
                                let mut sent_ok = true;
                                for frame in &router_res.lcbp_frames {
                                    if sender
                                        .send(Message::Binary(frame.wire_bytes.clone().into()))
                                        .await
                                        .is_err()
                                    {
                                        sent_ok = false;
                                        break;
                                    }
                                }
                                if sent_ok {
                                    send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok()
                                } else {
                                    false
                                }
                            }
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::SubscriptionControl {
                        subscription_id,
                        status,
                        limit_minor,
                    } => {
                        let req = SubscriptionControlRequest {
                            status,
                            limit_minor,
                        };
                        match state.control_subscription(&subscription_id, req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::SingleUseCard {
                        merchant_name,
                        exact_amount_minor,
                        currency,
                    } => {
                        let req = SingleUseCardRequest {
                            merchant_name,
                            exact_amount_minor,
                            currency,
                        };
                        match state.create_single_use_card(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::TimelineAction {
                        event_id,
                        action,
                        event_payload,
                    } => {
                        let req = TimelineActionRequest {
                            event_id,
                            action,
                            event_payload,
                        };
                        match state.timeline_action(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::ProjectToggle { project_id } => {
                        match state.toggle_project(&project_id) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::ProjectAdd {
                        title,
                        category,
                        next_action,
                        due_hint,
                    } => {
                        let req = AddProjectRequest {
                            title,
                            category,
                            next_action,
                            due_hint,
                        };
                        match state.add_project(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::UpdatePreferences {
                        display_name,
                        dietary,
                        lunch_budget_minor,
                        monthly_budget_minor,
                        home_address,
                        work_address,
                        frequent_contacts,
                    } => {
                        let req = UpdatePreferencesRequest {
                            display_name,
                            dietary,
                            lunch_budget_minor,
                            monthly_budget_minor,
                            home_address,
                            work_address,
                            frequent_contacts,
                        };
                        match state.update_preferences(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::Share { card } => match state.share_card(card) {
                        Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                        Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                            .await
                            .is_ok(),
                    },

                    WsClientCommand::GetShare { share_id } => {
                        match state.get_shared_card(&share_id) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::LedgerJournal => match state.ledger_journal() {
                        Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                        Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                            .await
                            .is_ok(),
                    },

                    // ========================================================
                    // Auth Multiplexed RPC Actions
                    // ========================================================
                    WsClientCommand::AuthStatus => match state.auth_status() {
                        Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                        Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                            .await
                            .is_ok(),
                    },

                    WsClientCommand::AuthLogin {
                        email,
                        password,
                        device_label,
                    } => {
                        let req = AuthLoginRequest {
                            email,
                            password,
                            device_label,
                        };
                        match state.auth_login(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::AuthRegister {
                        email,
                        password,
                        display_name,
                        region,
                        locale,
                        currency,
                    } => {
                        let req = AuthRegisterRequest {
                            email,
                            password,
                            display_name,
                            region,
                            locale,
                            currency,
                        };
                        match state.auth_register(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::AuthPasskeyLogin {
                        email,
                        credential_id,
                        device_label,
                    } => {
                        let req = AuthPasskeyLoginRequest {
                            email,
                            credential_id,
                            device_label,
                        };
                        match state.auth_passkey_login(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::AuthRegisterPasskey {
                        device_name,
                        user_id,
                    } => {
                        let req = AuthRegisterPasskeyRequest {
                            device_name,
                            user_id,
                        };
                        match state.auth_register_passkey(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::AuthRevokeSession { session_id } => {
                        let req = AuthRevokeSessionRequest { session_id };
                        match state.auth_revoke_session(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::AuthLogout { session_id } => {
                        let req = AuthLogoutRequest { session_id };
                        match state.auth_logout(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::AuthRegion {
                        region,
                        locale,
                        currency,
                    } => {
                        let req = AuthRegionRequest {
                            region,
                            locale,
                            currency,
                        };
                        match state.auth_update_region(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    // ========================================================
                    // MCP Hub Multiplexed RPC Actions
                    // ========================================================
                    WsClientCommand::McpList => {
                        let resp = state.mcp_list();
                        send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok()
                    }

                    WsClientCommand::McpToggle {
                        server_id,
                        connected,
                    } => {
                        let req = McpToggleRequest {
                            server_id,
                            connected,
                        };
                        match state.mcp_toggle(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::McpRegister {
                        name,
                        endpoint_url,
                        category,
                    } => {
                        let req = McpRegisterRequest {
                            name,
                            endpoint_url,
                            category,
                        };
                        match state.mcp_register(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::McpCall {
                        server_id,
                        tool_name,
                        arguments,
                    } => {
                        let req = McpCallRequest {
                            server_id,
                            tool_name,
                            arguments,
                        };
                        match state.mcp_call_with_wire(req) {
                            Ok((frames, resp)) => {
                                let mut sent_ok = true;
                                for frame in &frames {
                                    if sender
                                        .send(Message::Binary(frame.wire_bytes.clone().into()))
                                        .await
                                        .is_err()
                                    {
                                        sent_ok = false;
                                        break;
                                    }
                                }
                                if sent_ok {
                                    send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok()
                                } else {
                                    false
                                }
                            }
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    // ========================================================
                    // Proactive & AI Autonomy Multiplexed RPC Actions
                    // ========================================================
                    WsClientCommand::ProactiveSnapshot => {
                        let resp = state.proactive_snapshot();
                        send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok()
                    }

                    WsClientCommand::ProactiveDismiss { pulse_id } => {
                        let req = ProactivePulseIdRequest { pulse_id };
                        match state.proactive_dismiss(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::ProactiveSnooze { pulse_id, minutes } => {
                        let req = ProactiveSnoozeRequest { pulse_id, minutes };
                        match state.proactive_snooze(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::ProactiveAct { pulse_id } => {
                        let req = ProactivePulseIdRequest { pulse_id };
                        match state.proactive_act_with_wire(req) {
                            Ok((maybe_frame, resp)) => {
                                let mut sent_ok = true;
                                if let Some(frame) = maybe_frame {
                                    if sender
                                        .send(Message::Binary(frame.wire_bytes.into()))
                                        .await
                                        .is_err()
                                    {
                                        sent_ok = false;
                                    }
                                }
                                if sent_ok {
                                    send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok()
                                } else {
                                    false
                                }
                            }
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::AutonomyUpdate {
                        global_level,
                        domain,
                        level,
                    } => {
                        let req = AutonomyUpdateRequest {
                            global_level,
                            domain,
                            level,
                        };
                        match state.autonomy_update(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::PermissionResolve {
                        request_id,
                        decision,
                    } => {
                        let req = PermissionResolveRequest {
                            request_id,
                            decision,
                        };
                        match state.permission_resolve_with_wire(req) {
                            Ok((wire_frame, resp)) => {
                                if sender
                                    .send(Message::Binary(wire_frame.wire_bytes.into()))
                                    .await
                                    .is_err()
                                {
                                    false
                                } else {
                                    send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok()
                                }
                            }
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::AuditUndo { audit_id } => {
                        let req = AuditUndoRequest { audit_id };
                        match state.audit_undo(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    // ========================================================
                    // Proactive Routines & Recent Card History RPC Actions
                    // ========================================================
                    WsClientCommand::RoutinesList => {
                        let resp = state.routines_list();
                        send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok()
                    }

                    WsClientCommand::RoutineToggle {
                        routine_id,
                        enabled,
                    } => {
                        let req = RoutineToggleRequest {
                            routine_id,
                            enabled,
                        };
                        match state.routine_toggle(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::RoutineCreate {
                        title,
                        trigger_label,
                        action_summary,
                        domain,
                    } => {
                        let req = RoutineCreateRequest {
                            title,
                            trigger_label,
                            action_summary,
                            domain,
                        };
                        match state.routine_create(req) {
                            Ok(resp) => send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok(),
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::RoutineRun { routine_id } => {
                        let req = RoutineRunRequest { routine_id };
                        match state.routine_run_with_wire(req) {
                            Ok((maybe_frame, resp)) => {
                                let mut sent_ok = true;
                                if let Some(frame) = maybe_frame {
                                    if sender
                                        .send(Message::Binary(frame.wire_bytes.into()))
                                        .await
                                        .is_err()
                                    {
                                        sent_ok = false;
                                    }
                                }
                                if sent_ok {
                                    send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok()
                                } else {
                                    false
                                }
                            }
                            Err(err) => send_rpc_err(&mut sender, req_id, kind, &err.to_string())
                                .await
                                .is_ok(),
                        }
                    }

                    WsClientCommand::HistoryList => {
                        let resp = state.history_list();
                        send_rpc_ok(&mut sender, req_id, kind, resp).await.is_ok()
                    }
                };

                if !keep_alive {
                    return;
                }
            }
            Message::Binary(raw) => {
                // Support raw UTF-8 intent bytes or LCBP frames over binary WS messages.
                if let Ok(as_text) = std::str::from_utf8(&raw) {
                    if let Ok((router_res, _)) = state.execute_intent(as_text) {
                        for frame in &router_res.lcbp_frames {
                            if sender
                                .send(Message::Binary(frame.wire_bytes.clone().into()))
                                .await
                                .is_err()
                            {
                                return;
                            }
                        }
                    }
                }
            }
            Message::Ping(payload) => {
                if sender.send(Message::Pong(payload)).await.is_err() {
                    break;
                }
            }
            Message::Pong(_) => {}
            Message::Close(_) => break,
        }
    }
}

async fn handle_intent_ws<S>(
    sender: &mut S,
    state: &AppState,
    req_id: Option<String>,
    input: &str,
) -> bool
where
    S: SinkExt<Message> + Unpin,
{
    match state.execute_intent(input) {
        Ok((router_res, dto)) => {
            if req_id.is_some() {
                for frame in &router_res.lcbp_frames {
                    if sender
                        .send(Message::Binary(frame.wire_bytes.clone().into()))
                        .await
                        .is_err()
                    {
                        return false;
                    }
                }
                send_rpc_ok(sender, req_id, "intent", dto).await.is_ok()
            } else {
                // Legacy backward-compatible per-frame Binary + WsTelemetryEnvelope stream
                let last_idx = router_res.lcbp_frames.len().saturating_sub(1);
                for (idx, frame) in router_res.lcbp_frames.iter().enumerate() {
                    if sender
                        .send(Message::Binary(frame.wire_bytes.clone().into()))
                        .await
                        .is_err()
                    {
                        return false;
                    }
                    if let Ok(header) = LcbpHeaderDto::from_wire_bytes(&frame.wire_bytes) {
                        let env = WsTelemetryEnvelope {
                            kind: "intent_frame".to_string(),
                            frame_seq: frame.frame_seq,
                            lcbp_frame_hex: frame.wire_hex.clone(),
                            lcbp_header: header,
                            card: if idx == last_idx {
                                Some(dto.card.clone())
                            } else {
                                None
                            },
                            patch: None,
                            tier: Some(dto.tier.clone()),
                            latency_ms: Some(dto.latency_ms),
                            json_size_bytes: Some(dto.json_size_bytes),
                            wasm_telemetry: dto.wasm_telemetry.clone(),
                            stage_ms: Some(frame.estimated_delay_ms),
                            surface_directive: dto.surface_directive.clone(),
                            surface_meta: dto.surface_meta.clone(),
                        };
                        if let Ok(json) = serde_json::to_string(&env) {
                            if sender.send(Message::Text(json.into())).await.is_err() {
                                return false;
                            }
                        }
                    }
                }
                true
            }
        }
        Err(err) => send_rpc_err(sender, req_id, "intent", &err.to_string())
            .await
            .is_ok(),
    }
}

async fn handle_mutate_ws<S>(
    sender: &mut S,
    state: &AppState,
    req_id: Option<String>,
    card_id: u64,
    voice_command: &str,
    current_card: Option<liquid_primitives::CardSchema>,
) -> bool
where
    S: SinkExt<Message> + Unpin,
{
    match state.execute_mutate(card_id, voice_command, current_card) {
        Ok((wire_frame, dto)) => {
            if sender
                .send(Message::Binary(wire_frame.wire_bytes.clone().into()))
                .await
                .is_err()
            {
                return false;
            }
            if req_id.is_some() {
                send_rpc_ok(sender, req_id, "mutate", dto).await.is_ok()
            } else {
                let env = WsTelemetryEnvelope {
                    kind: "mutate_frame".to_string(),
                    frame_seq: wire_frame.frame_seq,
                    lcbp_frame_hex: dto.lcbp_frame_hex,
                    lcbp_header: dto.lcbp_header,
                    card: Some(dto.card),
                    patch: Some(dto.patch),
                    tier: Some("COMPONENT_PATCH".to_string()),
                    latency_ms: Some(dto.latency_ms),
                    json_size_bytes: None,
                    wasm_telemetry: None,
                    stage_ms: Some(0),
                    surface_directive: None,
                surface_meta: None,
                };
                if let Ok(json) = serde_json::to_string(&env) {
                    if sender.send(Message::Text(json.into())).await.is_err() {
                        return false;
                    }
                }
                true
            }
        }
        Err(err) => send_rpc_err(sender, req_id, "mutate", &err.to_string())
            .await
            .is_ok(),
    }
}

async fn handle_vision_ws<S>(
    sender: &mut S,
    state: &AppState,
    req_id: Option<String>,
    scene: &str,
    image_note: Option<&str>,
) -> bool
where
    S: SinkExt<Message> + Unpin,
{
    match state.execute_vision(scene, image_note) {
        Ok((vision_res, dto)) => {
            if req_id.is_some() {
                for frame in &vision_res.frames {
                    if sender
                        .send(Message::Binary(frame.wire_bytes.clone().into()))
                        .await
                        .is_err()
                    {
                        return false;
                    }
                }
                send_rpc_ok(sender, req_id, "vision", dto).await.is_ok()
            } else {
                let last_idx = vision_res.frames.len().saturating_sub(1);
                let json_size = serde_json::to_vec(&dto.card).map(|v| v.len()).ok();
                for (idx, frame) in vision_res.frames.iter().enumerate() {
                    if sender
                        .send(Message::Binary(frame.wire_bytes.clone().into()))
                        .await
                        .is_err()
                    {
                        return false;
                    }
                    if let Ok(header) = LcbpHeaderDto::from_wire_bytes(&frame.wire_bytes) {
                        let env = WsTelemetryEnvelope {
                            kind: "vision_frame".to_string(),
                            frame_seq: frame.frame_seq,
                            lcbp_frame_hex: frame.wire_hex.clone(),
                            lcbp_header: header,
                            card: if idx == last_idx {
                                Some(dto.card.clone())
                            } else {
                                None
                            },
                            patch: None,
                            tier: Some("Tier 2 • L’Œil Vision".to_string()),
                            latency_ms: Some(dto.latency_ms),
                            json_size_bytes: json_size,
                            wasm_telemetry: dto.wasm_telemetry.clone(),
                            stage_ms: Some(frame.estimated_delay_ms),
                            surface_directive: None,
                surface_meta: None,
                        };
                        if let Ok(json) = serde_json::to_string(&env) {
                            if sender.send(Message::Text(json.into())).await.is_err() {
                                return false;
                            }
                        }
                    }
                }
                true
            }
        }
        Err(err) => send_rpc_err(sender, req_id, "vision", &err.to_string())
            .await
            .is_ok(),
    }
}

fn extract_raw_req_meta(raw: &str) -> (Option<String>, String) {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) {
        let req_id = val
            .get("req_id")
            .and_then(|v| v.as_str())
            .map(String::from);
        let kind = val
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("error")
            .to_string();
        (req_id, kind)
    } else {
        (None, "error".to_string())
    }
}

async fn send_rpc_ok<S, T>(
    sender: &mut S,
    req_id: Option<String>,
    kind: &str,
    data: T,
) -> Result<(), ()>
where
    S: SinkExt<Message> + Unpin,
    T: Serialize,
{
    let resp = WsRpcResponse::ok(req_id, kind, data);
    match serde_json::to_string(&resp) {
        Ok(txt) => sender.send(Message::Text(txt.into())).await.map_err(|_| ()),
        Err(err) => {
            warn!("failed to serialize WS RPC response for {kind}: {err}");
            Err(())
        }
    }
}

async fn send_rpc_err<S>(
    sender: &mut S,
    req_id: Option<String>,
    kind: &str,
    message: &str,
) -> Result<(), ()>
where
    S: SinkExt<Message> + Unpin,
{
    let resp = WsRpcResponse::err(req_id, kind, message);
    if let Ok(txt) = serde_json::to_string(&resp) {
        if sender.send(Message::Text(txt.into())).await.is_err() {
            warn!("failed to send error envelope over /ws/lcbp");
            return Err(());
        }
    }
    Ok(())
}
