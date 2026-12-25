//! Axum 0.8 HTTP REST + Binary WebSocket router for `liquid-gateway` v0.5.0.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::HeaderValue;
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;
use tracing::info;

use crate::dto::{
    AddProjectRequest, AuditUndoRequest, AuditUndoResponse, AuthLoginRequest, AuthLogoutRequest,
    AuthPasskeyLoginRequest, AuthRegionRequest, AuthRegisterPasskeyRequest,
    AuthRegisterPasskeyResponse, AuthRegisterRequest, AuthRevokeSessionRequest,
    AuthSessionResponse, AuthStatusResponse, AutonomyUpdateRequest, AutonomyUpdateResponse,
    BootstrapResponse, FxRatesResponse, HealthResponse, HistoryListResponse, IntentRequest,
    IntentResponse, LedgerJournalResponse, LedgerTransferRequest, LedgerTransferResponse,
    McpCallRequest, McpCallResponse, McpListResponse, McpRegisterRequest, McpRegisterResponse,
    McpToggleRequest, McpToggleResponse, MutateRequest, MutateResponse, P2pChallengeRequest,
    P2pChallengeResponse, PayExecuteRequest, PayExecuteResponse, PermissionResolveRequest,
    PermissionResolveResponse, PersistCardRequest, PersistedCardResponse,
    PersistedCardsListResponse, ProactiveActResponse, ProactivePulseIdRequest,
    ProactivePulseUpdateResponse, ProactiveSnapshotResponse, ProactiveSnoozeRequest,
    RoutineCreateRequest, RoutineMutationResponse, RoutineRunRequest, RoutineRunResponse,
    RoutineToggleRequest, RoutinesListResponse, ShareCardRequest, ShareResponse,
    SharedCardResponse, SingleUseCardRequest, SingleUseCardResponse, SpendingAnalyticsResponse,
    SubscriptionControlRequest, SubscriptionControlResponse, TimelineActionRequest,
    TimelineActionResponse, ToggleProjectResponse, UpdatePreferencesRequest,
    UpdatePreferencesResponse, VisionRequest, VisionResponse,
};
use crate::error::GatewayError;
use crate::middleware::security_and_rate_limit_middleware;
use crate::state::AppState;
use crate::ws::ws_lcbp_handler;

/// Constructs the complete Axum router with all `/api/v1/*` endpoints, `/ws/lcbp`,
/// security headers + sliding-window rate-limiting middleware, optional compiled SPA
/// static serving (`ServeDir` + `index.html` fallback), CORS, and tracing.
pub fn build_http_router(state: Arc<AppState>) -> Router {
    let static_dir = state.config.static_dir.clone();

    let mut router = Router::new()
        // Observability & Health
        .route("/api/v1/health", get(health_handler))
        .route("/api/v1/metrics", get(metrics_handler))
        .route("/api/v1/bootstrap", get(bootstrap_handler))
        .route("/api/v1/history", get(history_list_handler))
        .route("/api/v1/preferences", post(update_preferences_handler))
        // Core AI & Vision Routing
        .route("/api/v1/intent", post(intent_handler))
        .route("/api/v1/mutate", post(mutate_handler))
        .route("/api/v1/vision", post(vision_handler))
        // Live FX Rates
        .route("/api/v1/fx/rates", get(fx_rates_handler))
        // Ledger, Signed Transfers, Spending Analytics & Virtual Cards
        .route("/api/v1/pay/execute", post(pay_execute_handler))
        .route("/api/v1/pay/p2p", post(p2p_challenge_handler))
        .route("/api/v1/ledger/journal", get(ledger_journal_handler))
        .route("/api/v1/ledger/transfer", post(ledger_transfer_handler))
        .route(
            "/api/v1/analytics/spending",
            get(spending_analytics_handler),
        )
        .route(
            "/api/v1/subscriptions/{id}/control",
            post(subscription_control_handler),
        )
        .route(
            "/api/v1/virtual-cards/single-use",
            post(single_use_card_handler),
        )
        // Timeline & Projects
        .route("/api/v1/timeline/action", post(timeline_action_handler))
        .route("/api/v1/projects/add", post(add_project_handler))
        .route("/api/v1/projects/{id}/toggle", post(toggle_project_handler))
        // Persisted & Shareable Cards (`/api/v1/cards/:id` + `/api/v1/share/:id`)
        .route("/api/v1/cards", get(list_persisted_cards_handler).post(persist_card_handler))
        .route("/api/v1/cards/{id}", get(get_persisted_card_handler))
        .route("/api/v1/share", post(share_card_handler))
        .route("/api/v1/share/{id}", get(get_shared_card_handler))
        // Auth REST API
        .route("/api/v1/auth/status", get(auth_status_handler))
        .route("/api/v1/auth/login", post(auth_login_handler))
        .route("/api/v1/auth/register", post(auth_register_handler))
        .route("/api/v1/auth/passkey/login", post(auth_passkey_login_handler))
        .route(
            "/api/v1/auth/passkey/register",
            post(auth_register_passkey_handler),
        )
        .route(
            "/api/v1/auth/sessions/revoke",
            post(auth_revoke_session_handler),
        )
        .route("/api/v1/auth/logout", post(auth_logout_handler))
        .route("/api/v1/auth/region", post(auth_region_handler))
        // MCP Hub REST API
        .route("/api/v1/mcp/servers", get(mcp_list_handler))
        .route("/api/v1/mcp/toggle", post(mcp_toggle_handler))
        .route("/api/v1/mcp/register", post(mcp_register_handler))
        .route("/api/v1/mcp/call", post(mcp_call_handler))
        // Proactive & AI Autonomy REST API
        .route("/api/v1/proactive/snapshot", get(proactive_snapshot_handler))
        .route("/api/v1/proactive/dismiss", post(proactive_dismiss_handler))
        .route("/api/v1/proactive/snooze", post(proactive_snooze_handler))
        .route("/api/v1/proactive/act", post(proactive_act_handler))
        .route("/api/v1/autonomy/update", post(autonomy_update_handler))
        .route(
            "/api/v1/autonomy/permissions/resolve",
            post(permission_resolve_handler),
        )
        .route("/api/v1/autonomy/audit/undo", post(audit_undo_handler))
        // Proactive Routines REST API
        .route("/api/v1/routines/list", get(routines_list_handler))
        .route("/api/v1/routines/toggle", post(routine_toggle_handler))
        .route("/api/v1/routines/create", post(routine_create_handler))
        .route("/api/v1/routines/run", post(routine_run_handler))
        // Multiplexed Binary LCBP WebSocket
        .route("/ws/lcbp", get(ws_lcbp_handler));

    if let Some(dist) = static_dir {
        let index_html = dist.join("index.html");
        if index_html.is_file() {
            info!(
                static_dir = %dist.display(),
                "serving compiled Qelya Web OS SPA with /card/:id fallback"
            );
            let spa_service = ServeDir::new(&dist).fallback(ServeFile::new(index_html));
            router = router.fallback_service(spa_service);
        }
    }

    router
        .layer(middleware::from_fn_with_state(
            Arc::clone(&state),
            security_and_rate_limit_middleware,
        ))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn health_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<HealthResponse>, GatewayError> {
    Ok(Json(state.health()?))
}

async fn metrics_handler(State(state): State<Arc<AppState>>) -> Response {
    let body = state.prometheus_metrics();
    let mut resp = body.into_response();
    resp.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"),
    );
    resp
}

async fn bootstrap_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<BootstrapResponse>, GatewayError> {
    Ok(Json(state.bootstrap()?))
}

async fn intent_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<IntentRequest>,
) -> Result<Json<IntentResponse>, GatewayError> {
    let _ = req.active_card_id;
    let (_, resp) = state.execute_intent(&req.input)?;
    Ok(Json(resp))
}

async fn mutate_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<MutateRequest>,
) -> Result<Json<MutateResponse>, GatewayError> {
    let (_, resp) = state.execute_mutate(req.card_id, &req.voice_command, req.current_card)?;
    Ok(Json(resp))
}

async fn vision_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<VisionRequest>,
) -> Result<Json<VisionResponse>, GatewayError> {
    let (_, resp) = state.execute_vision(&req.scene, req.image_note.as_deref())?;
    Ok(Json(resp))
}

async fn fx_rates_handler(State(state): State<Arc<AppState>>) -> Json<FxRatesResponse> {
    Json(state.fx_rates())
}

async fn pay_execute_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<PayExecuteRequest>,
) -> Result<Json<PayExecuteResponse>, GatewayError> {
    let resp = state.execute_payment(req)?;
    Ok(Json(resp))
}

async fn ledger_transfer_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<LedgerTransferRequest>,
) -> Result<Json<LedgerTransferResponse>, GatewayError> {
    let resp = state.execute_ledger_transfer(req)?;
    Ok(Json(resp))
}

async fn spending_analytics_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<SpendingAnalyticsResponse>, GatewayError> {
    let resp = state.spending_analytics()?;
    Ok(Json(resp))
}

async fn subscription_control_handler(
    State(state): State<Arc<AppState>>,
    Path(sub_id): Path<String>,
    Json(req): Json<SubscriptionControlRequest>,
) -> Result<Json<SubscriptionControlResponse>, GatewayError> {
    let resp = state.control_subscription(&sub_id, req)?;
    Ok(Json(resp))
}

async fn single_use_card_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<SingleUseCardRequest>,
) -> Result<Json<SingleUseCardResponse>, GatewayError> {
    let resp = state.create_single_use_card(req)?;
    Ok(Json(resp))
}

async fn timeline_action_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<TimelineActionRequest>,
) -> Result<Json<TimelineActionResponse>, GatewayError> {
    let resp = state.timeline_action(req)?;
    Ok(Json(resp))
}

async fn toggle_project_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<ToggleProjectResponse>, GatewayError> {
    let resp = state.toggle_project(&project_id)?;
    Ok(Json(resp))
}

async fn persist_card_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<PersistCardRequest>,
) -> Result<Json<PersistedCardResponse>, GatewayError> {
    let resp = state.persist_card(req)?;
    Ok(Json(resp))
}

async fn get_persisted_card_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<PersistedCardResponse>, GatewayError> {
    let resp = state.get_persisted_card(&id)?;
    Ok(Json(resp))
}

async fn list_persisted_cards_handler(
    State(state): State<Arc<AppState>>,
) -> Json<PersistedCardsListResponse> {
    Json(state.list_persisted_cards(64))
}

async fn share_card_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ShareCardRequest>,
) -> Result<Json<ShareResponse>, GatewayError> {
    let resp = state.share_card(req.card)?;
    Ok(Json(resp))
}

async fn get_shared_card_handler(
    State(state): State<Arc<AppState>>,
    Path(share_id): Path<String>,
) -> Result<Json<SharedCardResponse>, GatewayError> {
    let resp = state.get_shared_card(&share_id)?;
    Ok(Json(resp))
}

async fn ledger_journal_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<LedgerJournalResponse>, GatewayError> {
    let resp = state.ledger_journal()?;
    Ok(Json(resp))
}

async fn update_preferences_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpdatePreferencesRequest>,
) -> Result<Json<UpdatePreferencesResponse>, GatewayError> {
    let resp = state.update_preferences(req)?;
    Ok(Json(resp))
}

async fn add_project_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AddProjectRequest>,
) -> Result<Json<ToggleProjectResponse>, GatewayError> {
    let resp = state.add_project(req)?;
    Ok(Json(resp))
}

async fn p2p_challenge_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<P2pChallengeRequest>,
) -> Result<Json<P2pChallengeResponse>, GatewayError> {
    let (_, resp) = state.create_p2p_challenge(req)?;
    Ok(Json(resp))
}

// ============================================================================
// Auth REST Handlers
// ============================================================================

async fn auth_status_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<AuthStatusResponse>, GatewayError> {
    Ok(Json(state.auth_status()?))
}

async fn auth_login_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AuthLoginRequest>,
) -> Result<Json<AuthSessionResponse>, GatewayError> {
    Ok(Json(state.auth_login(req)?))
}

async fn auth_register_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AuthRegisterRequest>,
) -> Result<Json<AuthSessionResponse>, GatewayError> {
    Ok(Json(state.auth_register(req)?))
}

async fn auth_passkey_login_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AuthPasskeyLoginRequest>,
) -> Result<Json<AuthSessionResponse>, GatewayError> {
    Ok(Json(state.auth_passkey_login(req)?))
}

async fn auth_register_passkey_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AuthRegisterPasskeyRequest>,
) -> Result<Json<AuthRegisterPasskeyResponse>, GatewayError> {
    Ok(Json(state.auth_register_passkey(req)?))
}

async fn auth_revoke_session_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AuthRevokeSessionRequest>,
) -> Result<Json<AuthStatusResponse>, GatewayError> {
    Ok(Json(state.auth_revoke_session(req)?))
}

async fn auth_logout_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AuthLogoutRequest>,
) -> Result<Json<AuthStatusResponse>, GatewayError> {
    Ok(Json(state.auth_logout(req)?))
}

async fn auth_region_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AuthRegionRequest>,
) -> Result<Json<AuthStatusResponse>, GatewayError> {
    Ok(Json(state.auth_update_region(req)?))
}

// ============================================================================
// MCP Hub REST Handlers
// ============================================================================

async fn mcp_list_handler(State(state): State<Arc<AppState>>) -> Json<McpListResponse> {
    Json(state.mcp_list())
}

async fn mcp_toggle_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<McpToggleRequest>,
) -> Result<Json<McpToggleResponse>, GatewayError> {
    Ok(Json(state.mcp_toggle(req)?))
}

async fn mcp_register_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<McpRegisterRequest>,
) -> Result<Json<McpRegisterResponse>, GatewayError> {
    Ok(Json(state.mcp_register(req)?))
}

async fn mcp_call_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<McpCallRequest>,
) -> Result<Json<McpCallResponse>, GatewayError> {
    let (_, resp) = state.mcp_call_with_wire(req)?;
    Ok(Json(resp))
}

// ============================================================================
// Proactive & AI Autonomy REST Handlers
// ============================================================================

async fn proactive_snapshot_handler(
    State(state): State<Arc<AppState>>,
) -> Json<ProactiveSnapshotResponse> {
    Json(state.proactive_snapshot())
}

async fn proactive_dismiss_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ProactivePulseIdRequest>,
) -> Result<Json<ProactivePulseUpdateResponse>, GatewayError> {
    Ok(Json(state.proactive_dismiss(req)?))
}

async fn proactive_snooze_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ProactiveSnoozeRequest>,
) -> Result<Json<ProactivePulseUpdateResponse>, GatewayError> {
    Ok(Json(state.proactive_snooze(req)?))
}

async fn proactive_act_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ProactivePulseIdRequest>,
) -> Result<Json<ProactiveActResponse>, GatewayError> {
    let (_, resp) = state.proactive_act_with_wire(req)?;
    Ok(Json(resp))
}

async fn autonomy_update_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AutonomyUpdateRequest>,
) -> Result<Json<AutonomyUpdateResponse>, GatewayError> {
    Ok(Json(state.autonomy_update(req)?))
}

async fn permission_resolve_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<PermissionResolveRequest>,
) -> Result<Json<PermissionResolveResponse>, GatewayError> {
    let (_, resp) = state.permission_resolve_with_wire(req)?;
    Ok(Json(resp))
}

async fn audit_undo_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AuditUndoRequest>,
) -> Result<Json<AuditUndoResponse>, GatewayError> {
    Ok(Json(state.audit_undo(req)?))
}

// ============================================================================
// Proactive Routines & Recent Card History REST Handlers
// ============================================================================

async fn routines_list_handler(State(state): State<Arc<AppState>>) -> Json<RoutinesListResponse> {
    Json(state.routines_list())
}

async fn routine_toggle_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RoutineToggleRequest>,
) -> Result<Json<RoutineMutationResponse>, GatewayError> {
    Ok(Json(state.routine_toggle(req)?))
}

async fn routine_create_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RoutineCreateRequest>,
) -> Result<Json<RoutineMutationResponse>, GatewayError> {
    Ok(Json(state.routine_create(req)?))
}

async fn routine_run_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RoutineRunRequest>,
) -> Result<Json<RoutineRunResponse>, GatewayError> {
    let (_, resp) = state.routine_run_with_wire(req)?;
    Ok(Json(resp))
}

async fn history_list_handler(State(state): State<Arc<AppState>>) -> Json<HistoryListResponse> {
    Json(state.history_list())
}
