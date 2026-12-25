import { parseLcbpBinary, parseLcbpHex } from './lcbp';
import {
  cacheSharedCardLocally,
  loadCachedSharedCard,
  savePersistedNotes,
} from './persistence';
import {
  fallbackAddProject,
  fallbackBootstrap,
  fallbackControlSubscription,
  fallbackCreateNote,
  fallbackCreateP2pChallenge,
  fallbackDeleteNote,
  fallbackExecutePayment,
  fallbackFxRates,
  fallbackGetCardSnapshot,
  fallbackGetSharedCard,
  fallbackHealth,
  fallbackIntent,
  fallbackLedgerJournal,
  fallbackLedgerTransfer,
  fallbackMarkets,
  fallbackMutate,
  fallbackNews,
  fallbackNotesList,
  fallbackRoutineCreate,
  fallbackRoutineRun,
  fallbackRoutinesList,
  fallbackRoutineToggle,
  fallbackSaveCardSnapshot,
  fallbackShareCard,
  fallbackSingleUseCard,
  fallbackSpendingAnalytics,
  fallbackTimelineAction,
  fallbackToggleProject,
  fallbackUpdateNote,
  fallbackUpdatePreferences,
  fallbackVision,
} from './offlineFallback';
import type {
  AuditUndoResponse,
  AuthLoginPayload,
  AuthPasskeyLoginRequestPayload,
  AuthRegisterPasskeyResponse,
  AuthRegisterRequestPayload,
  AuthSessionResponse,
  AuthStatusResponse,
  AuthUpdateRegionRequestPayload,
  AutonomyUpdateResponse,
  BootstrapResponse,
  CardSchema,
  CardSnapshotResponse,
  CreateRoutinePayload,
  FxRatesResponse,
  HealthStatusResponse,
  HistoryListResponse,
  IntentResponse,
  IntentStreamEvent,
  LedgerJournalResponse,
  LedgerTransferPayload,
  LedgerTransferResponse,
  MarketsResponse,
  McpCallResponse,
  McpListResponse,
  McpRegisterResponse,
  McpToggleResponse,
  MutateResponse,
  NewProjectPayload,
  NewsResponse,
  NoteDeleteResponse,
  NoteMutationResponse,
  NotesListResponse,
  P2pChallengeResponse,
  PayExecuteResponse,
  PermissionDecisionValue,
  PermissionResolveResponse,
  ProactiveActResponse,
  ProactivePulseUpdateResponse,
  ProactiveSnapshotResponse,
  RegisterMcpServerPayload,
  RoutineMutationResponse,
  RoutineRunResponse,
  RoutinesListResponse,
  ShareResponse,
  SharedCardResponse,
  SingleUseCardResponse,
  SpendingAnalyticsResponse,
  SubscriptionControlResponse,
  TelemetryFrameLog,
  TimelineActionResponse,
  ToggleProjectResponse,
  UpdateAutonomyPayload,
  UpdatePreferencesPayload,
  UpdatePreferencesResponse,
  VaultPayData,
  VisionResponse,
  VisionSceneId,
} from './types';

export interface ApiResult<T> {
  data: T;
  live: boolean;
  transport?: 'ws' | 'rest' | 'sse' | 'local';
}

export function buildTelemetryLogFromHex(params: {
  hex: string;
  source: 'ws-binary' | 'rest' | 'local-tier0';
  tier?: string;
  latencyMs?: number;
  jsonBytes?: number;
  wasmTelemetry?: TelemetryFrameLog['wasmTelemetry'];
  signatureHex?: string;
}): TelemetryFrameLog {
  const parsed = parseLcbpHex(params.hex);
  return {
    id: `frm-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
    timestamp: new Date().toLocaleTimeString('fr-FR', { hour12: false }),
    source: params.source,
    opCode: parsed.frameType,
    magicHex: parsed.magicHex,
    versionHex: parsed.versionHex,
    cardId: parsed.cardId,
    payloadLen: parsed.payloadLen,
    totalBytes: parsed.totalBytes,
    jsonBytes: params.jsonBytes,
    authTagHex: parsed.authTagHex,
    rawHex: parsed.rawHex,
    tier: params.tier,
    latencyMs: params.latencyMs,
    verifiedWire: parsed.valid,
    wasmTelemetry: params.wasmTelemetry,
    signatureHex: params.signatureHex,
  };
}

interface PendingRpc {
  resolve: (value: unknown) => void;
  reject: (reason: Error) => void;
  timer: number;
}

interface WsIncomingTextEnvelope {
  req_id?: string;
  kind?: string;
  ok?: boolean;
  data?: unknown;
  error?: string;
  lcbp_frame_hex?: string;
  tier?: string;
  latency_ms?: number;
  json_size_bytes?: number;
  wasm_telemetry?: TelemetryFrameLog['wasmTelemetry'];
}

/**
 * Multiplexed Real-Time WebSocket RPC + Binary LCBP v0.1 Client (`/ws/lcbp`).
 *
 * - Correlates RPC calls via `req_id` over `Message::Text({ req_id, kind, ok, data, error })`.
 * - Simultaneously streams authentic ChaCha20-Poly1305 `Message::Binary` LCBP v0.1 frames
 *   through `parseLcbpBinary` into TelemetryDrawer subscribers.
 * - Auto-reconnects with backoff and enforces a fast 1.5s connect budget so callers fall back
 *   cleanly to REST / offline mode if the gateway is unreachable.
 */
export class LiquidWsClient {
  private ws: WebSocket | null = null;
  private reconnectTimer: number | null = null;
  private reconnectDelayMs = 1200;
  private disposed = false;
  private reqSeq = 0;
  private pending = new Map<string, PendingRpc>();
  private openWaiters: Array<(opened: boolean) => void> = [];
  private frameListeners = new Set<(log: TelemetryFrameLog) => void>();
  private statusListeners = new Set<(connected: boolean) => void>();
  private connected = false;

  get isConnected(): boolean {
    return this.connected && this.ws?.readyState === WebSocket.OPEN;
  }

  subscribeFrames(listener: (log: TelemetryFrameLog) => void): () => void {
    this.frameListeners.add(listener);
    return () => {
      this.frameListeners.delete(listener);
    };
  }

  subscribeStatus(listener: (connected: boolean) => void): () => void {
    this.statusListeners.add(listener);
    listener(this.isConnected);
    return () => {
      this.statusListeners.delete(listener);
    };
  }

  private emitFrame(log: TelemetryFrameLog): void {
    for (const listener of this.frameListeners) {
      try {
        listener(log);
      } catch {
        // Isolate subscriber errors
      }
    }
  }

  private setConnected(next: boolean): void {
    if (this.connected === next) return;
    this.connected = next;
    for (const listener of this.statusListeners) {
      try {
        listener(next);
      } catch {
        // Isolate subscriber errors
      }
    }
  }

  private resolveOpenWaiters(opened: boolean): void {
    if (this.openWaiters.length === 0) return;
    const waiters = this.openWaiters;
    this.openWaiters = [];
    for (const resolve of waiters) {
      resolve(opened);
    }
  }

  private rejectAllPending(reason: string): void {
    if (this.pending.size === 0) return;
    const err = new Error(reason);
    for (const [, entry] of this.pending) {
      window.clearTimeout(entry.timer);
      entry.reject(err);
    }
    this.pending.clear();
  }

  connect(): void {
    if (typeof window === 'undefined') return;
    this.disposed = false;

    if (this.ws && (this.ws.readyState === WebSocket.OPEN || this.ws.readyState === WebSocket.CONNECTING)) {
      return;
    }

    if (this.reconnectTimer !== null) {
      window.clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }

    const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const wsUrl = `${proto}//${window.location.host}/ws/lcbp`;

    try {
      const ws = new WebSocket(wsUrl);
      ws.binaryType = 'arraybuffer';
      this.ws = ws;

      ws.onopen = () => {
        if (this.ws !== ws) return;
        this.reconnectDelayMs = 1200;
        this.setConnected(true);
        this.resolveOpenWaiters(true);
      };

      ws.onmessage = (event) => {
        if (this.ws !== ws) return;

        if (event.data instanceof ArrayBuffer) {
          const parsed = parseLcbpBinary(event.data);
          this.emitFrame({
            id: `ws-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
            timestamp: new Date().toLocaleTimeString('fr-FR', { hour12: false }),
            source: 'ws-binary',
            opCode: parsed.frameType,
            magicHex: parsed.magicHex,
            versionHex: parsed.versionHex,
            cardId: parsed.cardId,
            payloadLen: parsed.payloadLen,
            totalBytes: parsed.totalBytes,
            authTagHex: parsed.authTagHex,
            rawHex: parsed.rawHex,
            verifiedWire: parsed.valid,
          });
          return;
        }

        if (typeof event.data === 'string') {
          try {
            const msg = JSON.parse(event.data) as WsIncomingTextEnvelope;

            if (typeof msg.req_id === 'string' && this.pending.has(msg.req_id)) {
              const entry = this.pending.get(msg.req_id)!;
              this.pending.delete(msg.req_id);
              window.clearTimeout(entry.timer);
              if (msg.ok) {
                entry.resolve(msg.data);
              } else {
                entry.reject(new Error(msg.error || `WS RPC "${msg.kind ?? 'unknown'}" failed`));
              }
              return;
            }

            if (msg.lcbp_frame_hex) {
              this.emitFrame(
                buildTelemetryLogFromHex({
                  hex: msg.lcbp_frame_hex,
                  source: 'ws-binary',
                  tier: msg.tier,
                  latencyMs: msg.latency_ms,
                  jsonBytes: msg.json_size_bytes,
                  wasmTelemetry: msg.wasm_telemetry,
                })
              );
            }
          } catch {
            // Ignore non-JSON text pings
          }
        }
      };

      ws.onclose = () => {
        if (this.ws !== ws) return;
        this.ws = null;
        this.setConnected(false);
        this.resolveOpenWaiters(false);
        this.rejectAllPending('WebSocket /ws/lcbp closed');
        this.scheduleReconnect();
      };

      ws.onerror = () => {
        if (this.ws !== ws) return;
        this.setConnected(false);
        this.resolveOpenWaiters(false);
      };
    } catch {
      this.setConnected(false);
      this.resolveOpenWaiters(false);
      this.scheduleReconnect();
    }
  }

  private waitForOpen(timeoutMs = 1500): Promise<boolean> {
    if (typeof window === 'undefined') return Promise.resolve(false);
    if (this.ws?.readyState === WebSocket.OPEN) {
      return Promise.resolve(true);
    }

    this.connect();

    if (this.ws?.readyState === WebSocket.OPEN) {
      return Promise.resolve(true);
    }

    return new Promise<boolean>((resolve) => {
      let settled = false;
      const done = (opened: boolean) => {
        if (settled) return;
        settled = true;
        window.clearTimeout(timer);
        resolve(opened);
      };
      const timer = window.setTimeout(() => done(false), timeoutMs);
      this.openWaiters.push(done);
    });
  }

  async wsCall<T>(type: string, payload?: Record<string, unknown>, timeoutMs = 4500): Promise<T> {
    const isOpen = await this.waitForOpen(1500);
    if (!isOpen || !this.ws || this.ws.readyState !== WebSocket.OPEN) {
      throw new Error('WS /ws/lcbp not connected');
    }

    const reqId = `req_${++this.reqSeq}`;
    const framePayload = JSON.stringify({
      req_id: reqId,
      type,
      ...(payload ?? {}),
    });

    return new Promise<T>((resolve, reject) => {
      const timer = window.setTimeout(() => {
        this.pending.delete(reqId);
        reject(new Error(`WS RPC "${type}" timed out`));
      }, timeoutMs);

      this.pending.set(reqId, {
        resolve: resolve as (value: unknown) => void,
        reject,
        timer,
      });

      try {
        this.ws!.send(framePayload);
      } catch (err) {
        this.pending.delete(reqId);
        window.clearTimeout(timer);
        reject(err instanceof Error ? err : new Error('WS send failed'));
      }
    });
  }

  private scheduleReconnect(): void {
    if (this.disposed || this.reconnectTimer !== null || typeof window === 'undefined') return;
    const delay = this.reconnectDelayMs;
    this.reconnectDelayMs = Math.min(5000, Math.round(this.reconnectDelayMs * 1.6));
    this.reconnectTimer = window.setTimeout(() => {
      this.reconnectTimer = null;
      this.connect();
    }, delay);
  }

  dispose(): void {
    this.disposed = true;
    if (this.reconnectTimer !== null) {
      window.clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    this.resolveOpenWaiters(false);
    this.rejectAllPending('WebSocket client disposed');
    if (this.ws) {
      const ws = this.ws;
      this.ws = null;
      ws.close();
    }
    this.setConnected(false);
  }
}

/** Singleton multiplexed WebSocket RPC + Binary LCBP client shared by all API calls. */
export const liquidWs = new LiquidWsClient();

/** Backwards-compatible wrapper binding listeners to the shared `liquidWs` singleton. */
export class LcbpSocketClient {
  private unsubFrame: (() => void) | null = null;
  private unsubStatus: (() => void) | null = null;
  private onFrame: (log: TelemetryFrameLog) => void;
  private onStatus: (connected: boolean) => void;

  constructor(onFrame: (log: TelemetryFrameLog) => void, onStatus: (connected: boolean) => void) {
    this.onFrame = onFrame;
    this.onStatus = onStatus;
  }

  connect(): void {
    this.unsubFrame?.();
    this.unsubStatus?.();
    this.unsubFrame = liquidWs.subscribeFrames(this.onFrame);
    this.unsubStatus = liquidWs.subscribeStatus(this.onStatus);
    liquidWs.connect();
  }

  dispose(): void {
    this.unsubFrame?.();
    this.unsubStatus?.();
    this.unsubFrame = null;
    this.unsubStatus = null;
  }
}

async function fetchJsonWithTimeout<T>(url: string, init?: RequestInit, timeoutMs = 4500): Promise<T> {
  const controller = new AbortController();
  const timer = window.setTimeout(() => controller.abort(), timeoutMs);
  try {
    const res = await fetch(url, {
      ...init,
      signal: controller.signal,
      headers: {
        'Content-Type': 'application/json',
        ...(init?.headers ?? {}),
      },
    });
    if (!res.ok) {
      let detail = `HTTP ${res.status}`;
      try {
        const body = (await res.json()) as { error?: string; message?: string };
        if (typeof body?.error === 'string' && body.error.trim()) {
          detail = body.error.trim();
        } else if (typeof body?.message === 'string' && body.message.trim()) {
          detail = body.message.trim();
        }
      } catch {
        // Non-JSON error body
      }
      throw new Error(detail);
    }
    return (await res.json()) as T;
  } finally {
    window.clearTimeout(timer);
  }
}

function isWsTransportFailure(err: unknown): boolean {
  if (!(err instanceof Error)) return true;
  const msg = err.message.toLowerCase();
  return (
    msg.includes('not connected') ||
    msg.includes('closed') ||
    msg.includes('timed out') ||
    msg.includes('send failed') ||
    msg.includes('disposed')
  );
}

async function callGateway<T>(
  wsType: string,
  wsPayload: Record<string, unknown> | undefined,
  restCall: () => Promise<T>,
  fallbackCall: () => T
): Promise<ApiResult<T>> {
  try {
    const data = await liquidWs.wsCall<T>(wsType, wsPayload);
    return { data, live: true, transport: 'ws' };
  } catch {
    try {
      const data = await restCall();
      return { data, live: true, transport: 'rest' };
    } catch {
      return { data: fallbackCall(), live: false, transport: 'local' };
    }
  }
}

async function callLiveGateway<T>(
  wsType: string,
  wsPayload: Record<string, unknown> | undefined,
  restCall: () => Promise<T>
): Promise<ApiResult<T>> {
  try {
    const data = await liquidWs.wsCall<T>(wsType, wsPayload);
    return { data, live: true, transport: 'ws' };
  } catch (err) {
    if (!isWsTransportFailure(err)) {
      throw err;
    }
    const data = await restCall();
    return { data, live: true, transport: 'rest' };
  }
}

export function apiBootstrap(): Promise<ApiResult<BootstrapResponse>> {
  return callGateway(
    'bootstrap',
    undefined,
    () => fetchJsonWithTimeout<BootstrapResponse>('/api/v1/bootstrap'),
    () => fallbackBootstrap()
  );
}

export function apiRunIntent(input: string, activeCardId?: number): Promise<ApiResult<IntentResponse>> {
  const payload: Record<string, unknown> = { input };
  if (activeCardId !== undefined) payload.active_card_id = activeCardId;
  return callGateway(
    'intent',
    payload,
    () =>
      fetchJsonWithTimeout<IntentResponse>('/api/v1/intent', {
        method: 'POST',
        body: JSON.stringify(payload),
      }),
    () => fallbackIntent(input)
  );
}

export const apiIntent = apiRunIntent;

export function apiMutateCard(
  cardId: number,
  voiceCommand: string,
  currentCard: CardSchema
): Promise<ApiResult<MutateResponse>> {
  const payload = { card_id: cardId, voice_command: voiceCommand, current_card: currentCard };
  return callGateway(
    'mutate',
    payload,
    () =>
      fetchJsonWithTimeout<MutateResponse>('/api/v1/mutate', {
        method: 'POST',
        body: JSON.stringify(payload),
      }),
    () => fallbackMutate(currentCard, voiceCommand)
  );
}

export const apiMutate = apiMutateCard;

export function apiRunVision(scene: VisionSceneId, imageNote?: string): Promise<ApiResult<VisionResponse>> {
  const payload: Record<string, unknown> = { scene };
  if (imageNote) payload.image_note = imageNote;
  return callGateway(
    'vision',
    payload,
    () =>
      fetchJsonWithTimeout<VisionResponse>('/api/v1/vision', {
        method: 'POST',
        body: JSON.stringify(payload),
      }),
    () => fallbackVision(scene)
  );
}

export const apiVision = apiRunVision;

export function apiExecutePayment(params: {
  challenge_id: string;
  idempotency_key: string;
  hold_duration_ms: number;
  merchant_name: string;
  amount_minor: number;
  currency: string;
}): Promise<ApiResult<PayExecuteResponse>> {
  const wirePayload = {
    challenge_id: params.challenge_id,
    idempotency_key: params.idempotency_key,
    hold_duration_ms: params.hold_duration_ms,
  };
  return callGateway(
    'pay_execute',
    wirePayload,
    () =>
      fetchJsonWithTimeout<PayExecuteResponse>('/api/v1/pay/execute', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      }),
    () =>
      fallbackExecutePayment(
        params.challenge_id,
        params.merchant_name,
        params.amount_minor,
        params.currency
      )
  );
}

export function apiCreateP2pChallenge(
  recipientName: string,
  amountMinor: number,
  memo?: string
): Promise<ApiResult<P2pChallengeResponse>> {
  const payload: Record<string, unknown> = {
    recipient_name: recipientName,
    amount_minor: amountMinor,
  };
  if (memo) payload.memo = memo;
  return callGateway(
    'p2p_challenge',
    payload,
    () =>
      fetchJsonWithTimeout<P2pChallengeResponse>('/api/v1/pay/p2p', {
        method: 'POST',
        body: JSON.stringify(payload),
      }),
    () => fallbackCreateP2pChallenge(recipientName, amountMinor, memo)
  );
}

export function apiControlSubscription(
  subId: string,
  status: 'active' | 'frozen' | 'capped',
  limitMinor?: number
): Promise<ApiResult<SubscriptionControlResponse>> {
  const wsPayload: Record<string, unknown> = {
    subscription_id: subId,
    status,
  };
  if (limitMinor !== undefined) wsPayload.limit_minor = limitMinor;

  return callGateway(
    'subscription_control',
    wsPayload,
    () =>
      fetchJsonWithTimeout<SubscriptionControlResponse>(
        `/api/v1/subscriptions/${encodeURIComponent(subId)}/control`,
        {
          method: 'POST',
          body: JSON.stringify({ status, limit_minor: limitMinor }),
        }
      ),
    () => fallbackControlSubscription(subId, status, limitMinor)
  );
}

export function apiCreateSingleUseCard(
  merchantName: string,
  exactAmountMinor: number,
  currency = 'EUR'
): Promise<ApiResult<SingleUseCardResponse>> {
  const payload = {
    merchant_name: merchantName,
    exact_amount_minor: exactAmountMinor,
    currency,
  };
  return callGateway(
    'single_use_card',
    payload,
    () =>
      fetchJsonWithTimeout<SingleUseCardResponse>('/api/v1/virtual-cards/single-use', {
        method: 'POST',
        body: JSON.stringify(payload),
      }),
    () => fallbackSingleUseCard(merchantName, exactAmountMinor, currency)
  );
}

export function apiTimelineAction(
  eventId: string,
  action: 'notify_contact' | 'shift_15m' | 'add_event',
  eventPayload?: Record<string, unknown>
): Promise<ApiResult<TimelineActionResponse>> {
  const payload: Record<string, unknown> = {
    event_id: eventId,
    action,
  };
  if (eventPayload) payload.event_payload = eventPayload;
  return callGateway(
    'timeline_action',
    payload,
    () =>
      fetchJsonWithTimeout<TimelineActionResponse>('/api/v1/timeline/action', {
        method: 'POST',
        body: JSON.stringify(payload),
      }),
    () => fallbackTimelineAction(eventId, action, eventPayload)
  );
}

export function apiToggleProject(projectId: string): Promise<ApiResult<ToggleProjectResponse>> {
  return callGateway(
    'project_toggle',
    { project_id: projectId },
    () =>
      fetchJsonWithTimeout<ToggleProjectResponse>(
        `/api/v1/projects/${encodeURIComponent(projectId)}/toggle`,
        {
          method: 'POST',
          body: JSON.stringify({}),
        }
      ),
    () => fallbackToggleProject(projectId)
  );
}

export function apiAddProject(payload: NewProjectPayload): Promise<ApiResult<ToggleProjectResponse>> {
  const wirePayload: Record<string, unknown> = {
    title: payload.title,
    category: payload.category,
    next_action: payload.next_action,
  };
  if (payload.due_hint) wirePayload.due_hint = payload.due_hint;
  return callGateway(
    'project_add',
    wirePayload,
    () =>
      fetchJsonWithTimeout<ToggleProjectResponse>('/api/v1/projects/add', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      }),
    () => fallbackAddProject(payload)
  );
}

export function apiUpdatePreferences(
  prefs: UpdatePreferencesPayload
): Promise<ApiResult<UpdatePreferencesResponse>> {
  const wirePayload: Record<string, unknown> = { ...prefs };
  return callGateway(
    'update_preferences',
    wirePayload,
    () =>
      fetchJsonWithTimeout<UpdatePreferencesResponse>('/api/v1/preferences', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      }),
    () => fallbackUpdatePreferences(prefs)
  );
}

export async function apiShareCard(card: CardSchema, pinned = false): Promise<ApiResult<ShareResponse>> {
  try {
    const snap = await fetchJsonWithTimeout<CardSnapshotResponse>('/api/v1/cards', {
      method: 'POST',
      body: JSON.stringify({ card, pinned, source: 'web' }),
    });
    cacheSharedCardLocally(snap.id, card);
    return {
      data: {
        share_id: snap.id,
        share_url: snap.share_url || `/card/${snap.id}`,
      },
      live: true,
      transport: 'rest',
    };
  } catch {
    const res = await callGateway(
      'share',
      { card },
      () =>
        fetchJsonWithTimeout<ShareResponse>('/api/v1/share', {
          method: 'POST',
          body: JSON.stringify({ card }),
        }),
      () => fallbackShareCard(card)
    );
    cacheSharedCardLocally(res.data.share_id, card);
    return res;
  }
}

export async function apiGetSharedCard(shareId: string): Promise<ApiResult<SharedCardResponse>> {
  // 1. Prefer v0.5.0 gateway ring-buffer card snapshot endpoint (/api/v1/cards/:id)
  try {
    const snap = await fetchJsonWithTimeout<CardSnapshotResponse>(
      `/api/v1/cards/${encodeURIComponent(shareId)}`,
      undefined,
      3000
    );
    if (snap && snap.card) {
      cacheSharedCardLocally(snap.id || shareId, snap.card);
      return {
        data: {
          share_id: snap.id || shareId,
          card: snap.card,
          created_at: snap.created_at || new Date().toISOString(),
        },
        live: true,
        transport: 'rest',
      };
    }
  } catch {
    // Fall through to /api/v1/share/:id or local cache
  }

  // 2. Fallback to legacy /api/v1/share/:id or localStorage cache
  const localHit = loadCachedSharedCard(shareId);
  return callGateway(
    'get_share',
    { share_id: shareId },
    () => fetchJsonWithTimeout<SharedCardResponse>(`/api/v1/share/${encodeURIComponent(shareId)}`, undefined, 3000),
    () => localHit ?? fallbackGetSharedCard(shareId)
  );
}

export function apiLedgerJournal(): Promise<ApiResult<LedgerJournalResponse>> {
  return callGateway(
    'ledger_journal',
    undefined,
    () => fetchJsonWithTimeout<LedgerJournalResponse>('/api/v1/ledger/journal'),
    () => fallbackLedgerJournal()
  );
}

// ============================================================================
// Wave 2: Auth & Multi-Region Identity (WS RPC first -> REST fallback)
// ============================================================================

export function apiAuthStatus(): Promise<ApiResult<AuthStatusResponse>> {
  return callLiveGateway(
    'auth_status',
    undefined,
    () => fetchJsonWithTimeout<AuthStatusResponse>('/api/v1/auth/status')
  );
}

export function apiAuthLogin(payload: AuthLoginPayload): Promise<ApiResult<AuthSessionResponse>> {
  const wirePayload: Record<string, unknown> = {
    email: payload.email,
    password: payload.password,
  };
  if (payload.device_label) wirePayload.device_label = payload.device_label;
  return callLiveGateway(
    'auth_login',
    wirePayload,
    () =>
      fetchJsonWithTimeout<AuthSessionResponse>('/api/v1/auth/login', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

export function apiAuthRegister(
  payload: AuthRegisterRequestPayload
): Promise<ApiResult<AuthSessionResponse>> {
  const wirePayload: Record<string, unknown> = {
    email: payload.email,
    password: payload.password,
    display_name: payload.display_name,
  };
  const resolvedRegion = payload.region ?? payload.data_region;
  if (resolvedRegion) wirePayload.region = resolvedRegion;
  if (payload.locale) wirePayload.locale = payload.locale;
  if (payload.currency) wirePayload.currency = payload.currency;
  return callLiveGateway(
    'auth_register',
    wirePayload,
    () =>
      fetchJsonWithTimeout<AuthSessionResponse>('/api/v1/auth/register', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

export function apiAuthPasskeyLogin(
  payload?: AuthPasskeyLoginRequestPayload
): Promise<ApiResult<AuthSessionResponse>> {
  const wirePayload: Record<string, unknown> = {};
  if (payload?.email) wirePayload.email = payload.email;
  if (payload?.credential_id) wirePayload.credential_id = payload.credential_id;
  if (payload?.device_label) wirePayload.device_label = payload.device_label;
  return callLiveGateway(
    'auth_passkey_login',
    wirePayload,
    () =>
      fetchJsonWithTimeout<AuthSessionResponse>('/api/v1/auth/passkey/login', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

export function apiAuthRegisterPasskey(
  deviceName: string,
  userId?: string
): Promise<ApiResult<AuthRegisterPasskeyResponse>> {
  const wirePayload: Record<string, unknown> = {
    device_name: deviceName,
  };
  if (userId) wirePayload.user_id = userId;
  return callLiveGateway(
    'auth_register_passkey',
    wirePayload,
    () =>
      fetchJsonWithTimeout<AuthRegisterPasskeyResponse>('/api/v1/auth/passkey/register', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

export function apiAuthRevokeSession(sessionId: string): Promise<ApiResult<AuthStatusResponse>> {
  const wirePayload = { session_id: sessionId };
  return callLiveGateway(
    'auth_revoke_session',
    wirePayload,
    () =>
      fetchJsonWithTimeout<AuthStatusResponse>('/api/v1/auth/sessions/revoke', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

export function apiAuthLogout(sessionId?: string): Promise<ApiResult<AuthStatusResponse>> {
  const wirePayload: Record<string, unknown> = {};
  if (sessionId) wirePayload.session_id = sessionId;
  return callLiveGateway(
    'auth_logout',
    wirePayload,
    () =>
      fetchJsonWithTimeout<AuthStatusResponse>('/api/v1/auth/logout', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

export function apiAuthUpdateRegion(
  payload: AuthUpdateRegionRequestPayload
): Promise<ApiResult<AuthStatusResponse>> {
  const wirePayload: Record<string, unknown> = {
    region: payload.region ?? payload.data_region ?? 'eu-west-paris',
  };
  if (payload.locale) wirePayload.locale = payload.locale;
  if (payload.currency) wirePayload.currency = payload.currency;
  return callLiveGateway(
    'auth_region',
    wirePayload,
    () =>
      fetchJsonWithTimeout<AuthStatusResponse>('/api/v1/auth/region', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

// ============================================================================
// Wave 2: Universal MCP Hub (WS RPC first -> REST fallback)
// ============================================================================

export function apiMcpList(): Promise<ApiResult<McpListResponse>> {
  return callLiveGateway(
    'mcp_list',
    undefined,
    () => fetchJsonWithTimeout<McpListResponse>('/api/v1/mcp/servers')
  );
}

export function apiMcpToggle(
  serverId: string,
  connected?: boolean
): Promise<ApiResult<McpToggleResponse>> {
  const wirePayload: Record<string, unknown> = { server_id: serverId };
  if (connected !== undefined) wirePayload.connected = connected;
  return callLiveGateway(
    'mcp_toggle',
    wirePayload,
    () =>
      fetchJsonWithTimeout<McpToggleResponse>('/api/v1/mcp/toggle', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

export function apiMcpRegister(
  payload: RegisterMcpServerPayload
): Promise<ApiResult<McpRegisterResponse>> {
  const wirePayload: Record<string, unknown> = {
    name: payload.name,
    endpoint_url: payload.endpoint_url,
  };
  if (payload.category) wirePayload.category = payload.category;
  return callLiveGateway(
    'mcp_register',
    wirePayload,
    () =>
      fetchJsonWithTimeout<McpRegisterResponse>('/api/v1/mcp/register', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

export function apiMcpCall(
  serverId: string,
  toolName: string,
  args?: Record<string, unknown>
): Promise<ApiResult<McpCallResponse>> {
  const wirePayload: Record<string, unknown> = {
    server_id: serverId,
    tool_name: toolName,
    arguments: args ?? {},
  };
  return callLiveGateway(
    'mcp_call',
    wirePayload,
    () =>
      fetchJsonWithTimeout<McpCallResponse>('/api/v1/mcp/call', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

// ============================================================================
// Wave 2: Proactive Sentinel & AI Autonomy (WS RPC first -> REST fallback)
// ============================================================================

export function apiProactiveSnapshot(): Promise<ApiResult<ProactiveSnapshotResponse>> {
  return callLiveGateway(
    'proactive_snapshot',
    undefined,
    () => fetchJsonWithTimeout<ProactiveSnapshotResponse>('/api/v1/proactive/snapshot')
  );
}

export function apiProactiveDismiss(
  pulseId: string
): Promise<ApiResult<ProactivePulseUpdateResponse>> {
  const wirePayload = { pulse_id: pulseId };
  return callLiveGateway(
    'proactive_dismiss',
    wirePayload,
    () =>
      fetchJsonWithTimeout<ProactivePulseUpdateResponse>('/api/v1/proactive/dismiss', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

export function apiProactiveSnooze(
  pulseId: string,
  minutes?: number
): Promise<ApiResult<ProactivePulseUpdateResponse>> {
  const wirePayload: Record<string, unknown> = { pulse_id: pulseId };
  if (minutes !== undefined) wirePayload.minutes = minutes;
  return callLiveGateway(
    'proactive_snooze',
    wirePayload,
    () =>
      fetchJsonWithTimeout<ProactivePulseUpdateResponse>('/api/v1/proactive/snooze', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

export function apiProactiveAct(pulseId: string): Promise<ApiResult<ProactiveActResponse>> {
  const wirePayload = { pulse_id: pulseId };
  return callLiveGateway(
    'proactive_act',
    wirePayload,
    () =>
      fetchJsonWithTimeout<ProactiveActResponse>('/api/v1/proactive/act', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

export function apiAutonomyUpdate(
  payload: UpdateAutonomyPayload
): Promise<ApiResult<AutonomyUpdateResponse>> {
  const wirePayload: Record<string, unknown> = {};
  if (payload.global_level !== undefined) wirePayload.global_level = payload.global_level;
  if (payload.domain !== undefined) wirePayload.domain = payload.domain;
  if (payload.level !== undefined) wirePayload.level = payload.level;
  return callLiveGateway(
    'autonomy_update',
    wirePayload,
    () =>
      fetchJsonWithTimeout<AutonomyUpdateResponse>('/api/v1/autonomy/update', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

export function apiResolvePermission(
  requestId: string,
  decision: PermissionDecisionValue
): Promise<ApiResult<PermissionResolveResponse>> {
  const wirePayload = {
    request_id: requestId,
    decision,
  };
  return callLiveGateway(
    'permission_resolve',
    wirePayload,
    () =>
      fetchJsonWithTimeout<PermissionResolveResponse>('/api/v1/autonomy/permissions/resolve', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

export function apiAuditUndo(auditId: string): Promise<ApiResult<AuditUndoResponse>> {
  const wirePayload = { audit_id: auditId };
  return callLiveGateway(
    'audit_undo',
    wirePayload,
    () =>
      fetchJsonWithTimeout<AuditUndoResponse>('/api/v1/autonomy/audit/undo', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      })
  );
}

// ============================================================================
// Wave 3: Proactive Routines & Recent Card History (WS RPC -> REST -> Fallback)
// ============================================================================

export function apiRoutinesList(): Promise<ApiResult<RoutinesListResponse>> {
  return callGateway(
    'routines_list',
    undefined,
    () => fetchJsonWithTimeout<RoutinesListResponse>('/api/v1/routines/list'),
    () => fallbackRoutinesList()
  );
}

export function apiRoutineToggle(
  routineId: string,
  enabled: boolean
): Promise<ApiResult<RoutineMutationResponse>> {
  const wirePayload = { routine_id: routineId, enabled };
  return callGateway(
    'routine_toggle',
    wirePayload,
    () =>
      fetchJsonWithTimeout<RoutineMutationResponse>('/api/v1/routines/toggle', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      }),
    () => fallbackRoutineToggle(routineId, enabled)
  );
}

export function apiRoutineCreate(
  payload: CreateRoutinePayload
): Promise<ApiResult<RoutineMutationResponse>> {
  const wirePayload: Record<string, unknown> = {
    title: payload.title,
    trigger_label: payload.trigger_label,
    action_summary: payload.action_summary,
  };
  if (payload.domain) wirePayload.domain = payload.domain;
  return callGateway(
    'routine_create',
    wirePayload,
    () =>
      fetchJsonWithTimeout<RoutineMutationResponse>('/api/v1/routines/create', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      }),
    () => fallbackRoutineCreate(payload)
  );
}

export function apiRoutineRun(routineId: string): Promise<ApiResult<RoutineRunResponse>> {
  const wirePayload = { routine_id: routineId };
  return callGateway(
    'routine_run',
    wirePayload,
    () =>
      fetchJsonWithTimeout<RoutineRunResponse>('/api/v1/routines/run', {
        method: 'POST',
        body: JSON.stringify(wirePayload),
      }),
    () => fallbackRoutineRun(routineId)
  );
}

export function apiHistoryList(): Promise<ApiResult<HistoryListResponse>> {
  return callGateway(
    'history_list',
    undefined,
    () => fetchJsonWithTimeout<HistoryListResponse>('/api/v1/history'),
    () => ({ recent_cards: [] })
  );
}

// ============================================================================
// v0.5.0 Production Gateway Sync (Health, Analytics, Ledger Transfer, Cards, FX)
// Always preserves graceful offline fallback with zero unhandled HTTP errors.
// ============================================================================

export async function apiHealth(): Promise<ApiResult<HealthStatusResponse>> {
  try {
    const data = await fetchJsonWithTimeout<HealthStatusResponse>('/api/v1/health', undefined, 2500);
    return { data, live: true, transport: 'rest' };
  } catch {
    return { data: fallbackHealth(), live: false, transport: 'local' };
  }
}

export async function apiSpendingAnalytics(
  vaultFallback?: VaultPayData
): Promise<ApiResult<SpendingAnalyticsResponse>> {
  try {
    const data = await fetchJsonWithTimeout<SpendingAnalyticsResponse>(
      '/api/v1/analytics/spending',
      undefined,
      3000
    );
    return { data, live: true, transport: 'rest' };
  } catch {
    return { data: fallbackSpendingAnalytics(vaultFallback), live: false, transport: 'local' };
  }
}

export async function apiLedgerTransfer(
  payload: LedgerTransferPayload
): Promise<ApiResult<LedgerTransferResponse>> {
  const wirePayload: Record<string, unknown> = {
    recipient_name: payload.recipient_name,
    amount_minor: payload.amount_minor,
    currency: payload.currency ?? 'EUR',
    ...(payload.memo ? { memo: payload.memo } : {}),
    ...(payload.category ? { category: payload.category } : {}),
    idempotency_key: payload.idempotency_key ?? `trf-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
  };
  try {
    const data = await fetchJsonWithTimeout<LedgerTransferResponse>('/api/v1/ledger/transfer', {
      method: 'POST',
      body: JSON.stringify(wirePayload),
    });
    return { data, live: true, transport: 'rest' };
  } catch {
    return { data: fallbackLedgerTransfer(payload), live: false, transport: 'local' };
  }
}

export async function apiSaveCardSnapshot(
  card: CardSchema,
  pinned = false
): Promise<ApiResult<CardSnapshotResponse>> {
  try {
    const data = await fetchJsonWithTimeout<CardSnapshotResponse>('/api/v1/cards', {
      method: 'POST',
      body: JSON.stringify({ card, pinned, source: 'web' }),
    });
    cacheSharedCardLocally(data.id, card);
    return { data, live: true, transport: 'rest' };
  } catch {
    const fallback = fallbackSaveCardSnapshot(card, pinned);
    cacheSharedCardLocally(fallback.id, card);
    return { data: fallback, live: false, transport: 'local' };
  }
}

export async function apiGetCardSnapshot(cardId: string): Promise<ApiResult<CardSnapshotResponse>> {
  try {
    const data = await fetchJsonWithTimeout<CardSnapshotResponse>(
      `/api/v1/cards/${encodeURIComponent(cardId)}`,
      undefined,
      3000
    );
    if (data && data.card) {
      cacheSharedCardLocally(data.id || cardId, data.card);
      return { data, live: true, transport: 'rest' };
    }
  } catch {
    // Fallback below
  }
  const cached = loadCachedSharedCard(cardId);
  if (cached) {
    return {
      data: {
        id: cached.share_id,
        share_url: `/card/${cached.share_id}`,
        source: 'local',
        pinned: false,
        created_at: cached.created_at,
        card: cached.card,
      },
      live: false,
      transport: 'local',
    };
  }
  return { data: fallbackGetCardSnapshot(cardId), live: false, transport: 'local' };
}

export async function apiFxRates(): Promise<ApiResult<FxRatesResponse>> {
  try {
    const data = await fetchJsonWithTimeout<FxRatesResponse>('/api/v1/fx/rates', undefined, 3000);
    return { data, live: true, transport: 'rest' };
  } catch {
    return { data: fallbackFxRates(), live: false, transport: 'local' };
  }
}

// ============================================================================
// v0.7.0 Living Intelligence Clients: SSE Stream Intent, Markets, News & Notes
// Strict zero-error contract: automatic seamless fallback on any network fault.
// ============================================================================

const STREAM_STAGE_LABELS: Record<string, string> = {
  understanding: 'Analyse de votre intention…',
  live_data: 'Données en direct…',
  composing: 'Composition de l’interface…',
  ready: 'Prêt',
};

function resolveCleanStageLabel(stage: string, serverLabel?: string): string {
  if (serverLabel && serverLabel.trim()) {
    const lower = serverLabel.toLowerCase();
    if (!lower.includes('lcbp') && !lower.includes('wasm') && !lower.includes('tier ')) {
      return serverLabel.trim();
    }
  }
  return STREAM_STAGE_LABELS[stage] ?? 'Composition de l’interface…';
}

/**
 * Progressive SSE Streaming Intent Client (`POST /api/v1/stream/intent`).
 * - Streams `text/event-stream` chunks progressively (`understanding` -> `live_data` -> `composing` -> `ready`)
 *   and invokes `onStage` in real time so `QelyaLivingOrb` displays live synthesis captions.
 * - Seamlessly falls back to `POST /api/v1/intent` and finally deterministic local fallback
 *   so zero console errors or unhandled HTTP errors ever surface.
 */
export async function apiStreamIntent(
  input: string,
  options?: {
    activeCardId?: number;
    onStage?: (event: IntentStreamEvent) => void;
    timeoutMs?: number;
  }
): Promise<ApiResult<IntentResponse>> {
  const payload: Record<string, unknown> = { input };
  if (options?.activeCardId !== undefined) {
    payload.active_card_id = options.activeCardId;
  }

  const emitStage = (stage: string, label?: string, progressPct = 20, response?: IntentResponse) => {
    try {
      options?.onStage?.({
        stage,
        label: resolveCleanStageLabel(stage, label),
        progress_pct: progressPct,
        response,
      });
    } catch {
      // Isolate UI callback errors
    }
  };

  emitStage('understanding', STREAM_STAGE_LABELS.understanding, 18);

  const controller = new AbortController();
  const timer = window.setTimeout(() => controller.abort(), options?.timeoutMs ?? 8000);

  try {
    const res = await fetch('/api/v1/stream/intent', {
      method: 'POST',
      signal: controller.signal,
      headers: {
        'Content-Type': 'application/json',
        Accept: 'text/event-stream',
      },
      body: JSON.stringify(payload),
    });

    const contentType = res.headers.get('content-type') ?? '';
    if (res.ok && contentType.includes('text/event-stream') && res.body) {
      const reader = res.body.getReader();
      const decoder = new TextDecoder('utf-8');
      let buffer = '';
      let readyResponse: IntentResponse | null = null;

      const processBlock = (rawBlock: string) => {
        const lines = rawBlock.split(/\r?\n/);
        let eventName = '';
        const dataLines: string[] = [];

        for (const line of lines) {
          if (line.startsWith('event:')) {
            eventName = line.slice(6).trim();
          } else if (line.startsWith('data:')) {
            dataLines.push(line.slice(5).trim());
          }
        }

        if (dataLines.length === 0) return;
        const dataRaw = dataLines.join('\n');
        if (!dataRaw || dataRaw === '[DONE]') return;

        try {
          const parsed = JSON.parse(dataRaw) as Partial<IntentStreamEvent> & {
            response?: IntentResponse;
            card?: CardSchema;
          };
          const stage = parsed.stage || eventName || 'composing';
          const pct = typeof parsed.progress_pct === 'number' ? parsed.progress_pct : 55;
          const resp = parsed.response ?? (parsed.card ? (parsed as unknown as IntentResponse) : undefined);
          emitStage(stage, parsed.label, pct, resp);
          if (resp && resp.card) {
            readyResponse = resp;
          }
        } catch {
          // Ignore malformed keep-alive or partial comment frames
        }
      };

      while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        buffer += decoder.decode(value, { stream: true });

        let boundaryIdx = buffer.search(/\r?\n\r?\n/);
        while (boundaryIdx !== -1) {
          const block = buffer.slice(0, boundaryIdx);
          const sepMatch = buffer.slice(boundaryIdx).match(/^\r?\n\r?\n/);
          buffer = buffer.slice(boundaryIdx + (sepMatch ? sepMatch[0].length : 2));
          if (block.trim()) {
            processBlock(block);
          }
          boundaryIdx = buffer.search(/\r?\n\r?\n/);
        }
      }

      if (buffer.trim()) {
        processBlock(buffer);
      }

      if (readyResponse) {
        return { data: readyResponse, live: true, transport: 'sse' };
      }
    }
  } catch {
    // Seamless fallback to REST /api/v1/intent and local engine below
  } finally {
    window.clearTimeout(timer);
  }

  emitStage('live_data', STREAM_STAGE_LABELS.live_data, 55);
  try {
    const restData = await fetchJsonWithTimeout<IntentResponse>(
      '/api/v1/intent',
      {
        method: 'POST',
        body: JSON.stringify(payload),
      },
      4500
    );
    emitStage('composing', STREAM_STAGE_LABELS.composing, 88);
    emitStage('ready', STREAM_STAGE_LABELS.ready, 100, restData);
    return { data: restData, live: true, transport: 'rest' };
  } catch {
    emitStage('composing', STREAM_STAGE_LABELS.composing, 88);
    const localData = fallbackIntent(input);
    emitStage('ready', STREAM_STAGE_LABELS.ready, 100, localData);
    return { data: localData, live: false, transport: 'local' };
  }
}

export async function apiGetMarkets(): Promise<ApiResult<MarketsResponse>> {
  try {
    const data = await fetchJsonWithTimeout<MarketsResponse>('/api/v1/markets', undefined, 3500);
    if (data && Array.isArray(data.assets) && data.assets.length > 0) {
      return { data, live: Boolean(data.live), transport: 'rest' };
    }
  } catch {
    // Graceful offline fallback
  }
  return { data: fallbackMarkets(), live: false, transport: 'local' };
}

export async function apiGetNews(): Promise<ApiResult<NewsResponse>> {
  try {
    const data = await fetchJsonWithTimeout<NewsResponse>('/api/v1/news', undefined, 3500);
    if (data && Array.isArray(data.items) && data.items.length > 0) {
      return { data, live: Boolean(data.live), transport: 'rest' };
    }
  } catch {
    // Graceful offline fallback
  }
  return { data: fallbackNews(), live: false, transport: 'local' };
}

export async function apiGetNotes(): Promise<ApiResult<NotesListResponse>> {
  try {
    const data = await fetchJsonWithTimeout<NotesListResponse>('/api/v1/notes', undefined, 3000);
    if (data && Array.isArray(data.notes)) {
      if (data.notes.length > 0) {
        savePersistedNotes(data.notes);
      }
      return { data, live: true, transport: 'rest' };
    }
  } catch {
    // Silent localStorage fallback
  }
  return { data: fallbackNotesList(), live: false, transport: 'local' };
}

export async function apiCreateNote(text: string, pinned = false): Promise<ApiResult<NoteMutationResponse>> {
  try {
    const data = await fetchJsonWithTimeout<NoteMutationResponse>(
      '/api/v1/notes',
      {
        method: 'POST',
        body: JSON.stringify({ text: text.trim(), pinned }),
      },
      3000
    );
    if (data && Array.isArray(data.notes)) {
      savePersistedNotes(data.notes);
      return { data, live: true, transport: 'rest' };
    }
  } catch {
    // Silent localStorage fallback
  }
  return { data: fallbackCreateNote(text, pinned), live: false, transport: 'local' };
}

export async function apiUpdateNote(
  id: string,
  patch: { text?: string; done?: boolean; pinned?: boolean }
): Promise<ApiResult<NoteMutationResponse>> {
  try {
    const data = await fetchJsonWithTimeout<NoteMutationResponse>(
      `/api/v1/notes/${encodeURIComponent(id)}`,
      {
        method: 'PATCH',
        body: JSON.stringify(patch),
      },
      3000
    );
    if (data && Array.isArray(data.notes)) {
      savePersistedNotes(data.notes);
      return { data, live: true, transport: 'rest' };
    }
  } catch {
    // Silent localStorage fallback
  }
  return { data: fallbackUpdateNote(id, patch), live: false, transport: 'local' };
}

export async function apiDeleteNote(id: string): Promise<ApiResult<NoteDeleteResponse>> {
  try {
    const data = await fetchJsonWithTimeout<NoteDeleteResponse>(
      `/api/v1/notes/${encodeURIComponent(id)}`,
      {
        method: 'DELETE',
      },
      3000
    );
    if (data && Array.isArray(data.notes)) {
      savePersistedNotes(data.notes);
      return { data, live: true, transport: 'rest' };
    }
  } catch {
    // Silent localStorage fallback
  }
  return { data: fallbackDeleteNote(id), live: false, transport: 'local' };
}




