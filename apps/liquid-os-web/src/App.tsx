import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Blocks, Bookmark, Command, Maximize2, Minimize2, RotateCcw, Sliders } from 'lucide-react';
import { QelyaMark } from './components/common/QelyaMark';
import {
  apiAddProject,
  apiAuditUndo,
  apiAuthLogin,
  apiAuthLogout,
  apiAuthPasskeyLogin,
  apiAuthRegister,
  apiAuthRegisterPasskey,
  apiAuthRevokeSession,
  apiAuthStatus,
  apiAuthUpdateRegion,
  apiAutonomyUpdate,
  apiBootstrap,
  apiControlSubscription,
  apiCreateP2pChallenge,
  apiCreateSingleUseCard,
  apiExecutePayment,
  apiHealth,
  apiLedgerJournal,
  apiLedgerTransfer,
  apiMcpCall,
  apiMcpList,
  apiMcpRegister,
  apiMcpToggle,
  apiMutateCard,
  apiProactiveAct,
  apiProactiveDismiss,
  apiProactiveSnapshot,
  apiProactiveSnooze,
  apiResolvePermission,
  apiRoutineCreate,
  apiRoutineRun,
  apiRoutinesList,
  apiRoutineToggle,
  apiRunIntent,
  apiRunVision,
  apiSaveCardSnapshot,
  apiShareCard,
  apiSpendingAnalytics,
  apiTimelineAction,
  apiToggleProject,
  apiUpdatePreferences,
  buildTelemetryLogFromHex,
  liquidWs,
} from './lib/api';
import { DEFAULT_PROACTIVE_ROUTINES } from './lib/offlineFallback';
import { tactileFeedback } from './lib/haptics';
import {
  loadPersistedState,
  savePersistedPatch,
  type PersistedVaultOverrides,
  type StoredCardEntry,
} from './lib/persistence';
import type {
  AuditLogEntryDto,
  AuthLoginPayload,
  AuthRegisterPayload,
  AuthStatusResponse,
  AuthUpdateRegionPayload,
  AutonomyPolicyDto,
  CardSchema,
  CreateRoutinePayload,
  LedgerJournalResponse,
  MasterDeckState,
  McpServerDto,
  NewProjectPayload,
  PaymentReceipt,
  PermissionDecisionValue,
  PermissionRequestDto,
  ProactivePulseDto,
  ProactiveRoutineDto,
  ProactiveSnapshotResponse,
  RadarMerchant,
  RecentTransaction,
  RegisterMcpServerPayload,
  SingleUseVirtualCard,
  SpendingAnalyticsResponse,
  TelemetryFrameLog,
  TimelineAddEventPayload,
  UpdateAutonomyPayload,
  UserPreferences,
  VaultPayData,
  VisionSceneId,
} from './lib/types';
import { MasterDeck } from './components/master/MasterDeck';
import { QuickPaySheet } from './components/master/QuickPaySheet';
import { EphemeralCardOverlay } from './components/ephemeral/EphemeralCardOverlay';
import { OmniInputBar } from './components/omni/OmniInputBar';
import { VisionViewfinder } from './components/omni/VisionViewfinder';
import { OnboardingOverlay } from './components/omni/OnboardingOverlay';
import { VirtualCardModal } from './components/omni/VirtualCardModal';
import { ProactivePulseStrip } from './components/proactive/ProactivePulseStrip';
import { PanoramicAmbientCanvas } from './components/panoramic/PanoramicAmbientCanvas';
import { ConnectedAppsSheet } from './components/overlays/ConnectedAppsSheet';
import {
  AutonomyCenterSheet,
  type AutonomyTabKey,
} from './components/overlays/AutonomyCenterSheet';
import { AuthAccountSheet } from './components/overlays/AuthAccountSheet';
import {
  ProfileSettingsSheet,
  type ProfilePreferencesPayload,
} from './components/overlays/ProfileSettingsSheet';
import { CommandPalette } from './components/overlays/CommandPalette';
import { CardHistorySheet } from './components/overlays/CardHistorySheet';
import { TelemetryDrawer } from './components/telemetry/TelemetryDrawer';
import { SharedCardPage } from './components/share/SharedCardPage';

const ONBOARDING_SEEN_KEY = 'liquid_os_onboarding_seen_v1';

const DEFAULT_AUTONOMY_POLICY: AutonomyPolicyDto = {
  global_level: 2,
  domain_levels: {},
};

function applyVaultOverrides(vault: VaultPayData, overrides?: PersistedVaultOverrides): VaultPayData {
  if (!overrides) return vault;
  const subStatuses = overrides.subscription_statuses ?? {};
  const subscriptions = vault.subscriptions.map((s) =>
    subStatuses[s.id] ? { ...s, status: subStatuses[s.id] } : s
  );
  const existingIds = new Set(vault.recent_transactions.map((t) => t.id));
  const extraTx = (overrides.extra_transactions ?? []).filter((t) => !existingIds.has(t.id));
  return {
    ...vault,
    checking_minor:
      typeof overrides.checking_minor === 'number' ? overrides.checking_minor : vault.checking_minor,
    vault_reserved_minor:
      typeof overrides.vault_reserved_minor === 'number'
        ? overrides.vault_reserved_minor
        : vault.vault_reserved_minor,
    remaining_to_live_minor:
      typeof overrides.remaining_to_live_minor === 'number'
        ? overrides.remaining_to_live_minor
        : vault.remaining_to_live_minor,
    subscriptions,
    recent_transactions: [...extraTx, ...vault.recent_transactions].slice(0, 12),
  };
}

function extractVaultOverrides(vault: VaultPayData): PersistedVaultOverrides {
  const subscription_statuses: Record<string, VaultPayData['subscriptions'][number]['status']> = {};
  for (const s of vault.subscriptions) {
    subscription_statuses[s.id] = s.status;
  }
  return {
    checking_minor: vault.checking_minor,
    vault_reserved_minor: vault.vault_reserved_minor,
    remaining_to_live_minor: vault.remaining_to_live_minor,
    subscription_statuses,
    extra_transactions: vault.recent_transactions.filter((t) => t.id !== 'tx-01' && t.id !== 'tx-02').slice(0, 8),
  };
}

interface ActiveEphemeral {
  card: CardSchema;
  tier: string;
  latencyMs: number;
  streaming?: boolean;
}

interface ToastState {
  message: string;
  undoAuditId?: string;
}

function getHeaderLocationLabel(region?: string | null): string {
  switch (region) {
    case 'us-east-virginia':
      return 'New York • US';
    case 'ap-northeast-tokyo':
      return 'Tokyo • JP';
    case 'af-west-dakar':
      return 'Dakar • SN';
    case 'eu-west-paris':
    default:
      return 'Paris • Marais';
  }
}

function getUserInitials(name?: string | null): string {
  const clean = (name ?? '').trim();
  if (!clean) return 'AM';
  const parts = clean.split(/\s+/).filter(Boolean);
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return `${parts[0][0] ?? ''}${parts[parts.length - 1][0] ?? ''}`.toUpperCase();
}

function buildDefaultMcpToolArgs(server: McpServerDto, toolName: string): Record<string, unknown> {
  const id = server.server_id.toLowerCase();
  const tool = toolName.toLowerCase();
  if (id.includes('knowledge') || tool === 'lookup_entity') {
    return { query: 'Champs-Élysées' };
  }
  if (id.includes('weather') || tool === 'get_forecast') {
    return { city: 'Paris' };
  }
  if (id.includes('flight') || tool === 'get_flight_status') {
    return { flight_code: 'AF274' };
  }
  if (id.includes('github') || tool === 'list_open_prs') {
    return { repo: 'liquid-os/liquid-cards' };
  }
  if (id.includes('spotify') || tool === 'get_focus_playlists') {
    return { mood: 'focus' };
  }
  if (tool === 'list_priority_emails') {
    return { limit: 4 };
  }
  return {};
}

export const App: React.FC = () => {
  // Check standalone viral route: /card/:id
  const sharedCardId = useMemo(() => {
    const match = window.location.pathname.match(/^\/card\/([^/]+)\/?$/);
    return match ? decodeURIComponent(match[1]) : null;
  }, []);

  if (sharedCardId) {
    return <SharedCardPage shareId={sharedCardId} />;
  }

  return <LiquidOsShell />;
};

const LiquidOsShell: React.FC = () => {
  const initialPersisted = useMemo(() => loadPersistedState(), []);

  const [masterDeck, setMasterDeck] = useState<MasterDeckState | null>(null);
  const [spendingAnalytics, setSpendingAnalytics] = useState<SpendingAnalyticsResponse | null>(null);
  const [userPreferences, setUserPreferences] = useState<UserPreferences>({
    display_name: 'Alex Moreau',
    dietary: ['Végétarien', 'Sans arachides'],
    lunch_budget_minor: 1800,
    monthly_budget_minor: 150000,
    home_address: '14 Rue de Turenne, Paris 4e',
    work_address: 'Station F, Paris 13e',
  });
  const [deckIndex, setDeckIndex] = useState<number>(() => initialPersisted.activeDeckIndex ?? 0);
  const [layoutMode, setLayoutMode] = useState<'compact' | 'wide'>(
    () => initialPersisted.layoutMode ?? 'compact'
  );
  const [isDesktopWideCapable, setIsDesktopWideCapable] = useState<boolean>(() =>
    typeof window !== 'undefined' ? window.innerWidth >= 1024 : false
  );
  const [gatewayLive, setGatewayLive] = useState(false);
  const [wsConnected, setWsConnected] = useState(false);
  const [devicePubkeyHex, setDevicePubkeyHex] = useState('');

  const [ephemeral, setEphemeral] = useState<ActiveEphemeral | null>(null);
  const [recentCards, setRecentCards] = useState<StoredCardEntry[]>(
    () => initialPersisted.recentCards ?? []
  );
  const [pinnedCards, setPinnedCards] = useState<StoredCardEntry[]>(
    () => initialPersisted.pinnedCards ?? []
  );
  const [intentBusy, setIntentBusy] = useState(false);
  const [mutating, setMutating] = useState(false);

  const [visionOpen, setVisionOpen] = useState(false);
  const [quickPayOpen, setQuickPayOpen] = useState(false);
  const [profileOpen, setProfileOpen] = useState(false);
  const [connectedAppsOpen, setConnectedAppsOpen] = useState(false);
  const [autonomyOpen, setAutonomyOpen] = useState(false);
  const [autonomyInitialTab, setAutonomyInitialTab] = useState<AutonomyTabKey>('autonomy');
  const [authOpen, setAuthOpen] = useState(false);
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [virtualCardModal, setVirtualCardModal] = useState<SingleUseVirtualCard | null>(null);

  // Wave 2/3 Ecosystem State (Auth, Connected Apps, Proactive Sentinel, Routines, AI Autonomy)
  const [authStatus, setAuthStatus] = useState<AuthStatusResponse | null>(null);
  const [mcpServers, setMcpServers] = useState<McpServerDto[]>([]);
  const [proactivePulses, setProactivePulses] = useState<ProactivePulseDto[]>([]);
  const [proactiveRoutines, setProactiveRoutines] = useState<ProactiveRoutineDto[]>(
    () =>
      initialPersisted.routines && initialPersisted.routines.length > 0
        ? initialPersisted.routines
        : structuredClone(DEFAULT_PROACTIVE_ROUTINES)
  );
  const [autonomyPolicy, setAutonomyPolicy] = useState<AutonomyPolicyDto>(
    () => initialPersisted.autonomyPolicy ?? DEFAULT_AUTONOMY_POLICY
  );
  const [pendingPermissions, setPendingPermissions] = useState<PermissionRequestDto[]>([]);
  const [aiAuditLog, setAiAuditLog] = useState<AuditLogEntryDto[]>([]);
  const [busyPulseId, setBusyPulseId] = useState<string | null>(null);
  const [busyServerId, setBusyServerId] = useState<string | null>(null);
  const [busyAutonomyActionId, setBusyAutonomyActionId] = useState<string | null>(null);
  const [busyRoutineId, setBusyRoutineId] = useState<string | null>(null);

  // Advanced Technical Inspector Drawer — unmounted until opened via ProfileSettingsSheet
  const [drawerOpen, setDrawerOpen] = useState(false);

  const [showOnboarding, setShowOnboarding] = useState(() => {
    try {
      return localStorage.getItem(ONBOARDING_SEEN_KEY) !== '1';
    } catch {
      return true;
    }
  });

  const [frames, setFrames] = useState<TelemetryFrameLog[]>([]);
  const [ledger, setLedger] = useState<LedgerJournalResponse | null>(null);
  const [toast, setToast] = useState<ToastState | null>(null);
  const toastTimerRef = useRef<number | null>(null);

  useEffect(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return;
    const mq = window.matchMedia('(min-width: 1024px)');
    const handleMediaChange = (e: MediaQueryListEvent) => setIsDesktopWideCapable(e.matches);
    setIsDesktopWideCapable(mq.matches);
    mq.addEventListener('change', handleMediaChange);
    return () => mq.removeEventListener('change', handleMediaChange);
  }, []);

  // Global Cmd+K / Ctrl+K Spotlight Command Palette shortcut
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        tactileFeedback.playTap('light');
        setCommandPaletteOpen((prev) => !prev);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  // Persist user preferences & state slices cleanly into localStorage
  useEffect(() => {
    savePersistedPatch({ layoutMode });
  }, [layoutMode]);

  useEffect(() => {
    savePersistedPatch({ activeDeckIndex: deckIndex });
  }, [deckIndex]);

  useEffect(() => {
    savePersistedPatch({ pinnedCards });
  }, [pinnedCards]);

  useEffect(() => {
    savePersistedPatch({ recentCards: recentCards.slice(0, 12) });
  }, [recentCards]);

  useEffect(() => {
    savePersistedPatch({ routines: proactiveRoutines });
  }, [proactiveRoutines]);

  useEffect(() => {
    savePersistedPatch({ autonomyPolicy });
  }, [autonomyPolicy]);

  const isPanoramic = layoutMode === 'wide' && isDesktopWideCapable;

  const refreshSpendingAnalytics = useCallback(async (vault?: VaultPayData) => {
    const res = await apiSpendingAnalytics(vault);
    setSpendingAnalytics(res.data);
  }, []);

  const persistVaultState = useCallback(
    (nextDeck: MasterDeckState) => {
      savePersistedPatch({ vaultOverrides: extractVaultOverrides(nextDeck.vault_pay) });
      void refreshSpendingAnalytics(nextDeck.vault_pay);
    },
    [refreshSpendingAnalytics]
  );

  const recordRecentCard = useCallback((card: CardSchema, tier: string, latencyMs: number) => {
    const openedAtLabel = new Date().toLocaleTimeString('fr-FR', {
      hour: '2-digit',
      minute: '2-digit',
    });
    const entry: StoredCardEntry = {
      id: `rec-${card.card_id}-${Date.now()}`,
      card,
      tier,
      latencyMs,
      openedAtLabel,
      savedAtIso: new Date().toISOString(),
    };
    setRecentCards((prev) => {
      const filtered = prev.filter(
        (existing) =>
          existing.card.card_id !== card.card_id &&
          existing.card.title.toLowerCase() !== card.title.toLowerCase()
      );
      return [entry, ...filtered].slice(0, 12);
    });
  }, []);

  const openEphemeralCard = useCallback(
    (next: ActiveEphemeral) => {
      setEphemeral(next);
      if (!next.streaming) {
        recordRecentCard(next.card, next.tier, next.latencyMs);
      }
    },
    [recordRecentCard]
  );

  const pushToast = useCallback((msg: string, undoAuditId?: string) => {
    if (toastTimerRef.current !== null) {
      window.clearTimeout(toastTimerRef.current);
      toastTimerRef.current = null;
    }
    setToast({ message: msg, undoAuditId });
    toastTimerRef.current = window.setTimeout(
      () => {
        setToast((prev) => (prev?.message === msg ? null : prev));
        toastTimerRef.current = null;
      },
      undoAuditId ? 5200 : 2800
    );
  }, []);

  const handleTogglePinCard = useCallback(
    (card: CardSchema, tier: string, latencyMs: number) => {
      setPinnedCards((prev) => {
        const exists = prev.some((p) => p.card.card_id === card.card_id);
        if (exists) {
          pushToast('Carte retirée des favoris');
          return prev.filter((p) => p.card.card_id !== card.card_id);
        }
        const openedAtLabel = new Date().toLocaleTimeString('fr-FR', {
          hour: '2-digit',
          minute: '2-digit',
        });
        const newEntry: StoredCardEntry = {
          id: `pin-${card.card_id}`,
          card,
          tier,
          latencyMs,
          openedAtLabel,
          savedAtIso: new Date().toISOString(),
          pinned: true,
        };
        void apiSaveCardSnapshot(card, true);
        pushToast('Carte épinglée dans vos favoris');
        return [newEntry, ...prev].slice(0, 24);
      });
    },
    [pushToast]
  );

  const handleRemovePinned = useCallback(
    (cardId: number) => {
      setPinnedCards((prev) => prev.filter((p) => p.card.card_id !== cardId));
      pushToast('Carte retirée des favoris');
    },
    [pushToast]
  );

  const applyProactiveSnapshot = useCallback((snap: ProactiveSnapshotResponse) => {
    setProactivePulses(snap.proactive_pulses ?? []);
    if (snap.proactive_routines && snap.proactive_routines.length > 0) {
      setProactiveRoutines(snap.proactive_routines);
    }
    if (snap.autonomy_policy) {
      setAutonomyPolicy(snap.autonomy_policy);
    }
    setPendingPermissions(snap.pending_permissions ?? []);
    setAiAuditLog(snap.ai_audit_log ?? []);
  }, []);

  const pushFrame = useCallback((log: TelemetryFrameLog) => {
    setFrames((prev) => {
      const matchIdx = prev.findIndex((f, i) => i < 4 && f.rawHex && f.rawHex === log.rawHex);
      if (matchIdx >= 0) {
        const existing = prev[matchIdx];
        const merged: TelemetryFrameLog = {
          ...existing,
          ...log,
          id: existing.id,
          source: existing.source === 'ws-binary' || log.source === 'ws-binary' ? 'ws-binary' : log.source,
          verifiedWire: existing.verifiedWire || log.verifiedWire,
          tier: log.tier ?? existing.tier,
          latencyMs: log.latencyMs ?? existing.latencyMs,
          jsonBytes: log.jsonBytes ?? existing.jsonBytes,
          wasmTelemetry: log.wasmTelemetry ?? existing.wasmTelemetry,
          signatureHex: log.signatureHex ?? existing.signatureHex,
        };
        const next = [...prev];
        next[matchIdx] = merged;
        return next;
      }
      return [log, ...prev].slice(0, 40);
    });
  }, []);

  const refreshLedger = useCallback(async () => {
    const res = await apiLedgerJournal();
    setLedger(res.data);
  }, []);

  // Connect Multiplexed Live WebSocket /ws/lcbp & Bootstrap Master Deck + v0.5.0 Health & Analytics
  useEffect(() => {
    let mounted = true;

    const unsubFrames = liquidWs.subscribeFrames((frm) => {
      if (mounted) pushFrame(frm);
    });
    const unsubStatus = liquidWs.subscribeStatus((connected) => {
      if (mounted) setWsConnected(connected);
    });
    liquidWs.connect();

    const init = async () => {
      const [boot, health] = await Promise.all([apiBootstrap(), apiHealth()]);
      if (!mounted) return;

      const persisted = loadPersistedState();
      const hydratedDeck: MasterDeckState = boot.live
        ? boot.data.master_deck
        : {
            ...boot.data.master_deck,
            vault_pay: applyVaultOverrides(boot.data.master_deck.vault_pay, persisted.vaultOverrides),
          };

      setMasterDeck(hydratedDeck);
      void refreshSpendingAnalytics(hydratedDeck.vault_pay);

      if (boot.data.user_preferences) {
        setUserPreferences(boot.data.user_preferences);
      }
      if (boot.data.auth_profile) {
        setAuthStatus(boot.data.auth_profile);
      }
      if (boot.data.mcp_servers) {
        setMcpServers(boot.data.mcp_servers);
      }
      if (boot.data.proactive_pulses) {
        setProactivePulses(boot.data.proactive_pulses);
      }
      if (boot.live && boot.data.proactive_routines && boot.data.proactive_routines.length > 0) {
        setProactiveRoutines(boot.data.proactive_routines);
      } else if (boot.live) {
        void apiRoutinesList()
          .then((rtRes) => {
            if (mounted && rtRes.data.routines?.length > 0) {
              setProactiveRoutines(rtRes.data.routines);
            }
          })
          .catch(() => {
            // Keep persisted/seeded consumer routines
          });
      }
      if (boot.data.recent_cards && boot.data.recent_cards.length > 0 && (persisted.recentCards?.length ?? 0) === 0) {
        const nowLabel = new Date().toLocaleTimeString('fr-FR', {
          hour: '2-digit',
          minute: '2-digit',
        });
        setRecentCards(
          boot.data.recent_cards.slice(0, 6).map((card, idx) => ({
            id: `boot-${card.card_id}-${idx}`,
            card,
            tier: 'En direct',
            latencyMs: 14,
            openedAtLabel: nowLabel,
            savedAtIso: new Date().toISOString(),
          }))
        );
      }
      if (boot.live && boot.data.autonomy_policy) {
        setAutonomyPolicy(boot.data.autonomy_policy);
      }
      if (boot.data.pending_permissions) {
        setPendingPermissions(boot.data.pending_permissions);
      }
      if (boot.data.ai_audit_log) {
        setAiAuditLog(boot.data.ai_audit_log);
      }
      setDevicePubkeyHex(boot.data.device_pubkey_hex);
      setGatewayLive(boot.live || health.live);
      void refreshLedger();
    };
    void init();

    return () => {
      mounted = false;
      if (toastTimerRef.current !== null) {
        window.clearTimeout(toastTimerRef.current);
      }
      unsubFrames();
      unsubStatus();
    };
  }, [pushFrame, refreshLedger, refreshSpendingAnalytics]);

  const handleChangeDeckIndex = useCallback((nextIdx: number) => {
    setDeckIndex((prev) => {
      if (prev !== nextIdx) {
        tactileFeedback.playDeckSwipe();
      }
      return nextIdx;
    });
  }, []);

  const handleToggleLayout = useCallback(() => {
    tactileFeedback.playTap('light');
    setLayoutMode((prev) => (prev === 'compact' ? 'wide' : 'compact'));
  }, []);

  const dismissOnboarding = useCallback(() => {
    setShowOnboarding(false);
    try {
      localStorage.setItem(ONBOARDING_SEEN_KEY, '1');
    } catch {
      // Ignore
    }
  }, []);

  // Direct Voice / Pill Mutation -> in-place card update
  const handleMutateVoice = useCallback(
    async (voiceCommand: string) => {
      if (!ephemeral) return;
      setMutating(true);
      try {
        const res = await apiMutateCard(ephemeral.card.card_id, voiceCommand, ephemeral.card);
        setGatewayLive(res.live);
        setEphemeral((prev) =>
          prev
            ? {
                ...prev,
                card: res.data.card,
                latencyMs: res.data.latency_ms,
              }
            : null
        );
        recordRecentCard(res.data.card, ephemeral.tier, res.data.latency_ms);
        if (res.data.lcbp_frame_hex) {
          pushFrame(
            buildTelemetryLogFromHex({
              hex: res.data.lcbp_frame_hex,
              source: res.transport === 'ws' ? 'ws-binary' : res.live ? 'rest' : 'local-tier0',
              tier: 'COMPONENT_PATCH',
              latencyMs: res.data.latency_ms,
            })
          );
        }
      } finally {
        setMutating(false);
      }
    },
    [ephemeral, pushFrame, recordRecentCard]
  );

  // L'Œil Vision Scan -> Progressive Streaming (Skeleton -> Materialized Card)
  const handleVisionScan = useCallback(
    async (scene: VisionSceneId, note?: string) => {
      setVisionOpen(false);
      setEphemeral({
        card: {
          card_id: 999001,
          title: 'L’Œil • Analyse en cours',
          subtitle: 'Lecture de la scène…',
          layer: 'EphemeralStack',
          tone: 'Action',
          revision: 0,
          nodes: [
            {
              ProgressSkeleton: {
                stage_label: 'Reconnaissance visuelle en cours…',
                progress_pct: 64,
                estimated_ms: 210,
              },
            },
          ],
        },
        tier: 'Tier 2 • L’Œil',
        latencyMs: 38,
        streaming: true,
      });

      const res = await apiRunVision(scene, note);
      setGatewayLive(res.live);

      for (const f of res.data.frames) {
        if (f.lcbp_frame_hex) {
          pushFrame(
            buildTelemetryLogFromHex({
              hex: f.lcbp_frame_hex,
              source: res.transport === 'ws' ? 'ws-binary' : res.live ? 'rest' : 'local-tier0',
              tier: 'Tier 2 • Vision',
              latencyMs: f.stage_ms,
              wasmTelemetry: res.data.wasm_telemetry,
            })
          );
        }
      }

      window.setTimeout(() => {
        openEphemeralCard({
          card: res.data.card,
          tier: 'Tier 2 • L’Œil',
          latencyMs: res.data.latency_ms,
          streaming: false,
        });
      }, 220);
    },
    [openEphemeralCard, pushFrame]
  );

  // Execute verified 800 ms hold-to-pay (uses /api/v1/ledger/transfer for P2P transfers, /api/v1/pay/execute for merchants)
  const handleExecutePayment = useCallback(
    async (params: {
      challenge_id: string;
      idempotency_key: string;
      hold_duration_ms: number;
      merchant_name: string;
      amount_minor: number;
      currency: string;
    }): Promise<PaymentReceipt | null> => {
      if (params.challenge_id.startsWith('chg-p2p-')) {
        const trf = await apiLedgerTransfer({
          recipient_name: params.merchant_name,
          amount_minor: params.amount_minor,
          currency: params.currency,
          idempotency_key: params.idempotency_key,
          category: 'Transfert',
        });
        setGatewayLive((prev) => prev || trf.live);
        setMasterDeck(trf.data.master_deck);
        persistVaultState(trf.data.master_deck);
        void refreshLedger();
        pushToast(`Transfert vers ${trf.data.recipient_name} confirmé`);
        return {
          receipt_id: trf.data.transfer_id,
          challenge_id: params.challenge_id,
          merchant_name: trf.data.recipient_name,
          amount_minor: trf.data.amount_minor,
          currency: trf.data.currency,
          signature_hex: trf.data.signature_hex || trf.data.receipt_hash,
          device_pubkey_hex: trf.data.device_pubkey_hex,
          settled_at: trf.data.settled_at,
          journal_entry_id: trf.data.journal_entry_id,
        };
      }

      const res = await apiExecutePayment(params);
      setGatewayLive((prev) => prev || res.live);
      setMasterDeck(res.data.master_deck);
      persistVaultState(res.data.master_deck);
      void refreshLedger();

      if (res.data.lcbp_close_frame_hex) {
        pushFrame(
          buildTelemetryLogFromHex({
            hex: res.data.lcbp_close_frame_hex,
            source: res.transport === 'ws' ? 'ws-binary' : res.live ? 'rest' : 'local-tier0',
            tier: 'Settlement • Ed25519',
            latencyMs: 24,
            signatureHex: res.data.receipt.signature_hex,
          })
        );
      }

      pushToast(`Reçu ${res.data.receipt.merchant_name} ajouté dans Argent`);
      return res.data.receipt;
    },
    [persistVaultState, pushFrame, pushToast, refreshLedger]
  );

  // Quick Pay P2P Transfer -> Issues real server-attested TX_CHALLENGE & opens VerifiedPayTrigger card
  const handleQuickPayP2P = useCallback(
    async (recipient: string, amountMinor: number, memo?: string) => {
      setIntentBusy(true);
      try {
        const res = await apiCreateP2pChallenge(recipient, amountMinor, memo);
        setGatewayLive((prev) => prev || res.live);
        openEphemeralCard({
          card: res.data.card,
          tier: 'Tier 0 • Local',
          latencyMs: 12,
        });
        if (res.data.lcbp_frame_hex) {
          pushFrame(
            buildTelemetryLogFromHex({
              hex: res.data.lcbp_frame_hex,
              source: res.transport === 'ws' ? 'ws-binary' : res.live ? 'rest' : 'local-tier0',
              tier: 'TX_CHALLENGE • P2P',
              latencyMs: 12,
            })
          );
        }
      } finally {
        setIntentBusy(false);
      }
    },
    [openEphemeralCard, pushFrame]
  );

  const handleControlSubscription = useCallback(
    async (subId: string, status: 'active' | 'frozen' | 'capped', limitMinor?: number) => {
      const res = await apiControlSubscription(subId, status, limitMinor);
      setGatewayLive((prev) => prev || res.live);
      setMasterDeck(res.data.master_deck);
      persistVaultState(res.data.master_deck);
      pushToast(
        status === 'frozen'
          ? 'Carte dédiée gelée instantanément'
          : status === 'capped'
          ? 'Plafond mensuel appliqué'
          : 'Abonnement réactivé'
      );
    },
    [persistVaultState, pushToast]
  );

  const handleTimelineAction = useCallback(
    async (
      eventId: string,
      action: 'notify_contact' | 'shift_15m' | 'add_event',
      eventPayload?: TimelineAddEventPayload | Record<string, unknown>
    ) => {
      const res = await apiTimelineAction(
        eventId,
        action,
        eventPayload as Record<string, unknown> | undefined
      );
      setGatewayLive(res.live);
      setMasterDeck((prev) => (prev ? { ...prev, living_timeline: res.data.living_timeline } : prev));
      pushToast(
        action === 'notify_contact'
          ? 'Message envoyé en un geste'
          : action === 'shift_15m'
          ? 'Rendez-vous décalé de +15 min'
          : 'Ajouté à votre journée'
      );
    },
    [pushToast]
  );

  const handleToggleProject = useCallback(async (projectId: string) => {
    const res = await apiToggleProject(projectId);
    setGatewayLive(res.live);
    setMasterDeck((prev) => (prev ? { ...prev, execution_deck: res.data.execution_deck } : prev));
  }, []);

  const handleAddProject = useCallback(
    async (payload: NewProjectPayload) => {
      const res = await apiAddProject(payload);
      setGatewayLive(res.live);
      setMasterDeck((prev) => (prev ? { ...prev, execution_deck: res.data.execution_deck } : prev));
      pushToast('Projet ajouté');
    },
    [pushToast]
  );

  const handleSavePreferences = useCallback(
    async (prefs: ProfilePreferencesPayload) => {
      const res = await apiUpdatePreferences(prefs);
      setGatewayLive(res.live);
      setUserPreferences(res.data.user_preferences);
      pushToast('Préférences enregistrées');
    },
    [pushToast]
  );

  const handleCreateVirtualCard = useCallback(
    async (
      merchantName: string,
      amountMinor: number,
      currency: string
    ): Promise<SingleUseVirtualCard | null> => {
      const res = await apiCreateSingleUseCard(merchantName, amountMinor, currency);
      setGatewayLive(res.live);
      pushToast(`Carte éphémère prête • ${merchantName}`);
      return res.data.virtual_card;
    },
    [pushToast]
  );

  const handleShareCard = useCallback(
    async (card: CardSchema) => {
      const isPinned = pinnedCards.some((p) => p.card.card_id === card.card_id);
      const res = await apiShareCard(card, isPinned);
      setGatewayLive((prev) => prev || res.live);
      const fullUrl = `${window.location.origin}${res.data.share_url}`;
      void navigator.clipboard?.writeText(fullUrl).catch(() => {});
      pushToast('Lien de partage copié');
      return res.data;
    },
    [pinnedCards, pushToast]
  );

  const handleShareActiveCard = useCallback(async () => {
    if (!ephemeral) return null;
    return handleShareCard(ephemeral.card);
  }, [ephemeral, handleShareCard]);

  // Submit telegraphic intent OR execute structured ActionChip / AlertBanner commands
  const handleRunIntent = useCallback(
    async (command: string) => {
      const trimmed = command.trim();
      if (!trimmed) return;
      const lower = trimmed.toLowerCase();

      // 1. Structured timeline:add:<title>:<hh>:<mm>:<location>
      if (trimmed === 'timeline_add_keynote' || lower.startsWith('timeline:add:')) {
        let title = 'Exposition Design Contemporain';
        let timeLabel = '19:00';
        let location = 'Station F • Paris 13e';

        if (lower.startsWith('timeline:add:')) {
          const rest = trimmed.slice('timeline:add:'.length);
          const match = rest.match(/^(.+?):(\d{1,2}:\d{2}):(.+)$/);
          if (match) {
            title = match[1].trim();
            timeLabel = match[2].trim();
            location = match[3].trim();
          } else {
            const parts = rest.split(':');
            if (parts[0]) title = parts[0].trim();
            if (parts[1]) timeLabel = parts[1].trim();
            if (parts.length > 2) location = parts.slice(2).join(':').trim();
          }
        }

        await handleTimelineAction('evt-new', 'add_event', {
          title,
          time_label: timeLabel,
          location,
        });
        setEphemeral(null);
        setDeckIndex(1);
        return;
      }

      // 2. Structured timeline:shift:<event_id> / timeline:notify:<event_id>
      if (lower.startsWith('timeline:shift:')) {
        const eventId = trimmed.slice('timeline:shift:'.length).trim();
        if (eventId) {
          await handleTimelineAction(eventId, 'shift_15m');
          setEphemeral(null);
          setDeckIndex(1);
        }
        return;
      }
      if (lower.startsWith('timeline:notify:')) {
        const eventId = trimmed.slice('timeline:notify:'.length).trim();
        if (eventId) {
          await handleTimelineAction(eventId, 'notify_contact');
        }
        return;
      }

      // 3. Structured virtual_card:issue:<merchant>:<amount_minor>
      if (lower.startsWith('virtual_card:issue:')) {
        const rest = trimmed.slice('virtual_card:issue:'.length);
        const lastColon = rest.lastIndexOf(':');
        if (lastColon > 0) {
          const merchant = rest.slice(0, lastColon).trim();
          const amountMinor = Number(rest.slice(lastColon + 1).trim());
          if (merchant && Number.isFinite(amountMinor) && amountMinor > 0) {
            const card = await handleCreateVirtualCard(merchant, amountMinor, 'EUR');
            if (card) setVirtualCardModal(card);
            return;
          }
        }
      }

      // 4. Structured sub:freeze:<sub_id> / sub:activate:<sub_id>
      if (lower.startsWith('sub:freeze:')) {
        const subId = trimmed.slice('sub:freeze:'.length).trim();
        if (subId) await handleControlSubscription(subId, 'frozen');
        return;
      }
      if (lower.startsWith('sub:activate:')) {
        const subId = trimmed.slice('sub:activate:'.length).trim();
        if (subId) await handleControlSubscription(subId, 'active');
        return;
      }

      // 5. Structured share:split:... / share:event:...
      if (lower.startsWith('share:')) {
        await handleShareActiveCard();
        return;
      }

      // 6. Structured dismiss:... / archive:receipt:...
      if (lower.startsWith('dismiss:') || lower.startsWith('archive:')) {
        setEphemeral(null);
        pushToast(
          lower.startsWith('archive:')
            ? 'Reçu enregistré dans Argent'
            : 'Carte fermée'
        );
        return;
      }

      // 7. Price alert confirmation without replacing active card
      if (lower.startsWith('price_alert:')) {
        pushToast('Alerte baisse de prix activée sur ce produit');
        return;
      }

      // 8. In-place voice-mutation chips when an ephemeral card is open
      const isInPlaceMutation =
        Boolean(ephemeral) &&
        (lower.includes('sans gluten') ||
          lower.includes('sans-gluten') ||
          lower.includes('ajoute 1 personne') ||
          lower.includes('+1 personne') ||
          lower.includes('plutôt demain') ||
          lower.includes('plutot demain') ||
          lower.includes('plafonne à') ||
          lower.includes('plafonne a'));

      if (isInPlaceMutation) {
        await handleMutateVoice(trimmed);
        return;
      }

      // 9. Standard consumer telegraphic intent (ma journée, envoyer 25 camille, dentiste 16h30, split, resto, abo, gare, comparer, payer)
      setIntentBusy(true);
      try {
        const res = await apiRunIntent(trimmed, ephemeral?.card.card_id);
        setGatewayLive(res.live);
        openEphemeralCard({
          card: res.data.card,
          tier: res.data.tier,
          latencyMs: res.data.latency_ms,
        });
        if (res.data.lcbp_frame_hex) {
          pushFrame(
            buildTelemetryLogFromHex({
              hex: res.data.lcbp_frame_hex,
              source: res.transport === 'ws' ? 'ws-binary' : res.live ? 'rest' : 'local-tier0',
              tier: res.data.tier,
              latencyMs: res.data.latency_ms,
              jsonBytes: res.data.json_size_bytes,
              wasmTelemetry: res.data.wasm_telemetry,
            })
          );
        }
      } finally {
        setIntentBusy(false);
      }
    },
    [
      ephemeral,
      handleControlSubscription,
      handleCreateVirtualCard,
      handleMutateVoice,
      handleShareActiveCard,
      handleTimelineAction,
      openEphemeralCard,
      pushFrame,
      pushToast,
    ]
  );

  // Split an existing recent transaction directly from ReceiptSheet
  const handleSplitTransaction = useCallback(
    (tx: RecentTransaction) => {
      void handleRunIntent('split ' + (tx.amount_minor / 100).toFixed(2) + ' 2');
    },
    [handleRunIntent]
  );

  // Synchronize OptionSelector choice with VerifiedPayTrigger inside the same ephemeral card
  const handleSelectOption = useCallback((_optId: string, priceMinor?: number | null, title?: string) => {
    if (typeof priceMinor !== 'number') return;
    setEphemeral((prev) => {
      if (!prev) return prev;
      const updatedNodes = prev.card.nodes.map((n) => {
        if ('VerifiedPayTrigger' in n) {
          return {
            VerifiedPayTrigger: {
              ...n.VerifiedPayTrigger,
              amount_minor: priceMinor,
              merchant_name: title ?? n.VerifiedPayTrigger.merchant_name,
            },
          };
        }
        return n;
      });
      return {
        ...prev,
        card: { ...prev.card, nodes: updatedNodes },
      };
    });
  }, []);

  const handleSelectRadarMerchant = useCallback(
    (merchant: RadarMerchant) => {
      const lower = merchant.name.toLowerCase();
      if (lower.includes('fnac')) {
        void handleRunIntent('comparer casque 349');
      } else if (lower.includes('poil')) {
        void handleRunIntent('payer 12.50 boulangerie');
      } else {
        void handleRunIntent('resto 15e 5min');
      }
    },
    [handleRunIntent]
  );

  // ============================================================================
  // Wave 2/3: Proactive Sentinel, Routines, Connected Apps (MCP), Autonomy & Auth
  // ============================================================================

  const handleOpenConnectedApps = useCallback(() => {
    tactileFeedback.playTap('light');
    setConnectedAppsOpen(true);
    void apiMcpList()
      .then((res) => {
        setGatewayLive(res.live);
        setMcpServers(res.data.servers);
      })
      .catch(() => {
        // Keep bootstrap state if offline
      });
  }, []);

  const handleOpenAutonomy = useCallback(
    (tab: AutonomyTabKey = 'autonomy') => {
      tactileFeedback.playTap('light');
      setAutonomyInitialTab(tab);
      setAutonomyOpen(true);
      void apiProactiveSnapshot()
        .then((res) => {
          setGatewayLive(res.live);
          applyProactiveSnapshot(res.data);
        })
        .catch(() => {
          // Keep bootstrap state if offline
        });
      void apiRoutinesList()
        .then((res) => {
          if (res.data.routines?.length > 0) {
            setProactiveRoutines(res.data.routines);
          }
        })
        .catch(() => {
          // Keep existing routines state
        });
    },
    [applyProactiveSnapshot]
  );

  const handleToggleRoutine = useCallback(
    async (routineId: string, enabled: boolean) => {
      setBusyRoutineId(routineId);
      try {
        const res = await apiRoutineToggle(routineId, enabled);
        setGatewayLive((prev) => prev || res.live);
        if (res.data.routines) {
          setProactiveRoutines(res.data.routines);
        }
        pushToast(
          res.data.routine.enabled
            ? `${res.data.routine.title} activée`
            : `${res.data.routine.title} en pause`
        );
      } catch (err) {
        pushToast(err instanceof Error ? err.message : 'Impossible de modifier cette routine');
      } finally {
        setBusyRoutineId(null);
      }
    },
    [pushToast]
  );

  const handleCreateRoutine = useCallback(
    async (payload: CreateRoutinePayload) => {
      setBusyRoutineId('creating');
      try {
        const res = await apiRoutineCreate(payload);
        setGatewayLive((prev) => prev || res.live);
        if (res.data.routines) {
          setProactiveRoutines(res.data.routines);
        }
        pushToast(`Routine « ${res.data.routine.title} » ajoutée`);
      } catch (err) {
        pushToast(err instanceof Error ? err.message : 'Impossible de créer cette routine');
      } finally {
        setBusyRoutineId(null);
      }
    },
    [pushToast]
  );

  const handleRunRoutine = useCallback(
    async (routineId: string) => {
      setBusyRoutineId(routineId);
      try {
        const res = await apiRoutineRun(routineId);
        setGatewayLive((prev) => prev || res.live);
        if (res.data.snapshot) {
          applyProactiveSnapshot(res.data.snapshot);
        }
        if (res.data.routines && res.data.routines.length > 0) {
          setProactiveRoutines(res.data.routines);
        } else if (res.data.routine) {
          setProactiveRoutines((prev) =>
            prev.map((r) =>
              r.routine_id === res.data.routine.routine_id ? res.data.routine : r
            )
          );
        }
        if (res.data.master_deck) {
          setMasterDeck(res.data.master_deck);
        }
        if (res.data.lcbp_frame_hex) {
          pushFrame(
            buildTelemetryLogFromHex({
              hex: res.data.lcbp_frame_hex,
              source: res.transport === 'ws' ? 'ws-binary' : res.live ? 'rest' : 'local-tier0',
              tier: 'Routine Proactive',
              latencyMs: 14,
            })
          );
        }
        if (res.data.card) {
          setAutonomyOpen(false);
          openEphemeralCard({
            card: res.data.card,
            tier:
              res.data.outcome.kind === 'permission_required'
                ? 'Autorisation IA'
                : 'Routine Proactive',
            latencyMs: 14,
          });
        }
        if (res.data.outcome.kind === 'auto_executed') {
          const audit = res.data.outcome.audit_entry;
          pushToast(
            res.data.outcome.message || `${res.data.routine.title} exécutée`,
            audit.can_undo ? audit.audit_id : undefined
          );
        } else if (res.data.outcome.kind === 'requires_biometric_pay') {
          pushToast(res.data.outcome.reason || 'Confirmation biométrique 800 ms requise');
        } else {
          pushToast(`Autorisation demandée • ${res.data.routine.title}`);
        }
      } catch (err) {
        pushToast(err instanceof Error ? err.message : 'Exécution de la routine indisponible');
      } finally {
        setBusyRoutineId(null);
      }
    },
    [applyProactiveSnapshot, openEphemeralCard, pushFrame, pushToast]
  );

  const handleOpenAuth = useCallback(() => {
    tactileFeedback.playTap('light');
    setAuthOpen(true);
    void apiAuthStatus()
      .then((res) => {
        setGatewayLive(res.live);
        setAuthStatus(res.data);
      })
      .catch(() => {
        // Keep bootstrap state if offline
      });
  }, []);

  const handleActPulse = useCallback(
    async (pulseId: string) => {
      setBusyPulseId(pulseId);
      try {
        const res = await apiProactiveAct(pulseId);
        setGatewayLive(res.live);
        applyProactiveSnapshot(res.data.snapshot);
        if (res.data.master_deck) {
          setMasterDeck(res.data.master_deck);
        }
        if (res.data.lcbp_frame_hex) {
          pushFrame(
            buildTelemetryLogFromHex({
              hex: res.data.lcbp_frame_hex,
              source: res.transport === 'ws' ? 'ws-binary' : 'rest',
              tier: 'Proactif • Sentinel',
              latencyMs: 12,
            })
          );
        }
        if (res.data.card) {
          openEphemeralCard({
            card: res.data.card,
            tier:
              res.data.outcome.kind === 'permission_required'
                ? 'Autorisation IA'
                : 'Proactif • En direct',
            latencyMs: 12,
          });
        }
        if (res.data.outcome.kind === 'auto_executed') {
          const audit = res.data.outcome.audit_entry;
          pushToast(
            res.data.outcome.message || 'Action exécutée automatiquement',
            audit.can_undo ? audit.audit_id : undefined
          );
        } else if (res.data.outcome.kind === 'requires_biometric_pay') {
          pushToast(res.data.outcome.reason || 'Confirmation biométrique 800 ms requise');
        }
      } catch (err) {
        pushToast(err instanceof Error ? err.message : 'Action proactive indisponible');
      } finally {
        setBusyPulseId(null);
      }
    },
    [applyProactiveSnapshot, openEphemeralCard, pushFrame, pushToast]
  );

  const handleSnoozePulse = useCallback(
    async (pulseId: string, minutes = 30) => {
      setBusyPulseId(pulseId);
      try {
        const res = await apiProactiveSnooze(pulseId, minutes);
        setGatewayLive(res.live);
        applyProactiveSnapshot(res.data.snapshot);
        pushToast(`Rappel reporté de ${minutes} min`);
      } catch (err) {
        pushToast(err instanceof Error ? err.message : 'Impossible de reporter ce rappel');
      } finally {
        setBusyPulseId(null);
      }
    },
    [applyProactiveSnapshot, pushToast]
  );

  const handleDismissPulse = useCallback(
    async (pulseId: string) => {
      setBusyPulseId(pulseId);
      try {
        const res = await apiProactiveDismiss(pulseId);
        setGatewayLive(res.live);
        applyProactiveSnapshot(res.data.snapshot);
      } catch (err) {
        pushToast(err instanceof Error ? err.message : 'Impossible de masquer cette suggestion');
      } finally {
        setBusyPulseId(null);
      }
    },
    [applyProactiveSnapshot, pushToast]
  );

  const handleUpdateAutonomy = useCallback(
    async (payload: UpdateAutonomyPayload) => {
      const actionKey = payload.domain
        ? `domain:${payload.domain}`
        : `global:${payload.global_level ?? ''}`;
      setBusyAutonomyActionId(actionKey);
      try {
        const res = await apiAutonomyUpdate(payload);
        setGatewayLive(res.live);
        applyProactiveSnapshot(res.data.snapshot);
        if (res.data.autonomy_policy) {
          setAutonomyPolicy(res.data.autonomy_policy);
        }
        pushToast('Niveau d’autonomie mis à jour');
      } catch (err) {
        pushToast(err instanceof Error ? err.message : 'Mise à jour impossible');
      } finally {
        setBusyAutonomyActionId(null);
      }
    },
    [applyProactiveSnapshot, pushToast]
  );

  const handleResolvePermission = useCallback(
    async (requestId: string, decision: PermissionDecisionValue) => {
      setBusyAutonomyActionId(requestId);
      try {
        const res = await apiResolvePermission(requestId, decision);
        setGatewayLive(res.live);
        applyProactiveSnapshot(res.data.snapshot);
        if (res.data.master_deck) {
          setMasterDeck(res.data.master_deck);
        }
        if (res.data.lcbp_frame_hex) {
          pushFrame(
            buildTelemetryLogFromHex({
              hex: res.data.lcbp_frame_hex,
              source: res.transport === 'ws' ? 'ws-binary' : 'rest',
              tier: 'Autonomie • Autorisation',
              latencyMs: 14,
            })
          );
        }
        if (res.data.card) {
          setEphemeral((prev) =>
            prev
              ? { ...prev, card: res.data.card, latencyMs: 14 }
              : { card: res.data.card, tier: 'Autonomie IA', latencyMs: 14 }
          );
        }

        const audit = res.data.resolution.audit_entry;
        const undoId =
          res.data.resolution.executed && audit.can_undo ? audit.audit_id : undefined;
        if (decision === 'deny') {
          pushToast('Action refusée');
        } else if (res.data.executed_side_effect) {
          pushToast(res.data.executed_side_effect, undoId);
        } else if (decision === 'approve_always_domain') {
          pushToast('Autonomie accordée pour ce domaine', undoId);
        } else {
          pushToast('Action autorisée et exécutée', undoId);
        }
      } catch (err) {
        pushToast(err instanceof Error ? err.message : 'Impossible de traiter cette autorisation');
      } finally {
        setBusyAutonomyActionId(null);
      }
    },
    [applyProactiveSnapshot, pushFrame, pushToast]
  );

  const handleUndoAudit = useCallback(
    async (auditId: string) => {
      setBusyAutonomyActionId(auditId);
      try {
        const res = await apiAuditUndo(auditId);
        setGatewayLive(res.live);
        applyProactiveSnapshot(res.data.snapshot);
        if (res.data.master_deck) {
          setMasterDeck(res.data.master_deck);
        }
        tactileFeedback.playSettledChime();
        pushToast(`Action annulée • ${res.data.audit_entry.action_title}`);
      } catch (err) {
        pushToast(err instanceof Error ? err.message : 'Impossible d’annuler cette action');
      } finally {
        setBusyAutonomyActionId(null);
      }
    },
    [applyProactiveSnapshot, pushToast]
  );

  const handleToggleMcpServer = useCallback(
    async (serverId: string, connected: boolean) => {
      setBusyServerId(serverId);
      try {
        const res = await apiMcpToggle(serverId, connected);
        setGatewayLive(res.live);
        setMcpServers(res.data.servers);
        if (res.data.proactive_pulses) {
          setProactivePulses(res.data.proactive_pulses);
        }
        pushToast(
          res.data.server.connected
            ? `${res.data.server.name} connecté`
            : `${res.data.server.name} déconnecté`
        );
      } catch (err) {
        pushToast(err instanceof Error ? err.message : 'Mise à jour de l’application impossible');
      } finally {
        setBusyServerId(null);
      }
    },
    [pushToast]
  );

  const handleRegisterMcpServer = useCallback(
    async (payload: RegisterMcpServerPayload) => {
      const res = await apiMcpRegister(payload);
      setGatewayLive(res.live);
      setMcpServers(res.data.servers);
      pushToast(`${res.data.server.name} ajouté aux apps connectées`);
    },
    [pushToast]
  );

  const handleQuickRunMcpServer = useCallback(
    async (server: McpServerDto) => {
      const firstTool = server.tools[0];
      if (!firstTool) {
        pushToast(`${server.name} ne propose aucun outil actif`);
        return;
      }
      setBusyServerId(server.server_id);
      try {
        const defaultArgs = buildDefaultMcpToolArgs(server, firstTool.name);
        const res = await apiMcpCall(server.server_id, firstTool.name, defaultArgs);
        setGatewayLive(res.live);
        if (res.data.servers) {
          setMcpServers(res.data.servers);
        }
        if (res.data.lcbp_frame_hex) {
          pushFrame(
            buildTelemetryLogFromHex({
              hex: res.data.lcbp_frame_hex,
              source: res.transport === 'ws' ? 'ws-binary' : 'rest',
              tier: `MCP • ${server.name}`,
              latencyMs: res.data.latency_ms,
            })
          );
        }
        setConnectedAppsOpen(false);
        openEphemeralCard({
          card: res.data.card,
          tier: `En direct • ${server.name}`,
          latencyMs: res.data.latency_ms,
        });
      } catch (err) {
        pushToast(err instanceof Error ? err.message : `Impossible d’ouvrir ${server.name}`);
      } finally {
        setBusyServerId(null);
      }
    },
    [openEphemeralCard, pushFrame, pushToast]
  );

  const handleAuthLogin = useCallback(
    async (payload: AuthLoginPayload) => {
      const res = await apiAuthLogin(payload);
      setGatewayLive(res.live);
      setAuthStatus(res.data.status);
      pushToast(`Connecté en tant que ${res.data.status.user?.display_name ?? payload.email}`);
    },
    [pushToast]
  );

  const handleAuthRegister = useCallback(
    async (payload: AuthRegisterPayload) => {
      const res = await apiAuthRegister({
        email: payload.email,
        password: payload.password,
        display_name: payload.display_name,
        region: payload.data_region,
        locale: payload.locale,
        currency: payload.currency,
      });
      setGatewayLive(res.live);
      setAuthStatus(res.data.status);
      pushToast(`Bienvenue ${res.data.status.user?.display_name ?? payload.display_name}`);
    },
    [pushToast]
  );

  const handleAuthPasskeyLogin = useCallback(
    async (email?: string) => {
      const res = await apiAuthPasskeyLogin(email ? { email } : undefined);
      setGatewayLive(res.live);
      setAuthStatus(res.data.status);
      pushToast(`Connexion Passkey réussie`);
    },
    [pushToast]
  );

  const handleAuthRegisterPasskey = useCallback(
    async (deviceName: string) => {
      const res = await apiAuthRegisterPasskey(deviceName, authStatus?.user?.user_id);
      setGatewayLive(res.live);
      setAuthStatus(res.data.status);
      pushToast(`Passkey « ${res.data.passkey.device_name} » enregistrée`);
    },
    [authStatus?.user?.user_id, pushToast]
  );

  const handleAuthUpdateRegion = useCallback(
    async (payload: AuthUpdateRegionPayload) => {
      const res = await apiAuthUpdateRegion({
        region: payload.data_region,
        locale: payload.locale,
        currency: payload.currency,
      });
      setGatewayLive(res.live);
      setAuthStatus(res.data);
      pushToast(`Région mise à jour • ${getHeaderLocationLabel(payload.data_region)}`);
    },
    [pushToast]
  );

  const handleAuthRevokeSession = useCallback(
    async (sessionId: string) => {
      const res = await apiAuthRevokeSession(sessionId);
      setGatewayLive(res.live);
      setAuthStatus(res.data);
      pushToast('Session révoquée');
    },
    [pushToast]
  );

  const handleAuthLogout = useCallback(async () => {
    const res = await apiAuthLogout(authStatus?.active_session_id ?? undefined);
    setGatewayLive(res.live);
    setAuthStatus(res.data);
    pushToast('Session déconnectée');
  }, [authStatus?.active_session_id, pushToast]);

  const clockLabel = masterDeck?.living_timeline.current_time_label ?? '12:14';
  const isLive = gatewayLive || wsConnected;
  const connectedAppsCount = useMemo(
    () => mcpServers.filter((s) => s.connected).length,
    [mcpServers]
  );
  const pendingPermissionCount = useMemo(
    () => pendingPermissions.filter((p) => p.status === 'pending').length,
    [pendingPermissions]
  );
  const activeUser = authStatus?.user ?? null;
  const headerLocationLabel = getHeaderLocationLabel(activeUser?.data_region);
  const userInitials = getUserInitials(activeUser?.display_name ?? userPreferences.display_name);

  const ephemeralHandlers = useMemo(
    () => ({
      onExecutePayment: handleExecutePayment,
      onControlSubscription: handleControlSubscription,
      onCreateVirtualCard: handleCreateVirtualCard,
      onVirtualCardCreated: (card: SingleUseVirtualCard) =>
        pushToast(`Carte éphémère prête • ${card.merchant_name}`),
      onShareCard: handleShareActiveCard,
      onToggleProject: handleToggleProject,
      onRunIntent: (cmd: string) => void handleRunIntent(cmd),
      onSelectOption: handleSelectOption,
      onResolvePermission: handleResolvePermission,
    }),
    [
      handleControlSubscription,
      handleCreateVirtualCard,
      handleExecutePayment,
      handleResolvePermission,
      handleRunIntent,
      handleSelectOption,
      handleShareActiveCard,
      handleToggleProject,
      pushToast,
    ]
  );

  const isActiveEphemeralPinned = useMemo(
    () => (ephemeral ? pinnedCards.some((p) => p.card.card_id === ephemeral.card.card_id) : false),
    [ephemeral, pinnedCards]
  );

  return (
    <div
      className={`os-stage ${drawerOpen ? 'os-stage--drawer-open' : ''}`}
      data-deck={String(deckIndex)}
      data-layout={layoutMode}
    >
      {/* Floating Frameless OLED Consumer Canvas (460px Compact or 1060px Dual-Pane Panoramic >=1024px) */}
      <main
        className={`os-chassis ${isPanoramic ? 'os-chassis--panoramic' : ''}`}
        id="liquid-os-chassis"
        data-deck={String(deckIndex)}
        data-layout={layoutMode}
      >
        <div className="os-panoramic-grid">
          {/* Left Primary Column (460px in panoramic desktop mode, 100% in compact/mobile) */}
          <div className="os-primary-pane">
            {/* Minimalist Consumer Top Header (zero developer jargon) */}
            <header className="os-header" aria-label="En-tête Qelya">
              <div className="os-header-left">
                <div className="os-brand-mark" aria-hidden="true" title="Qelya">
                  <QelyaMark size={18} />
                </div>
                <div className="os-context-meta">
                  <span className="os-clock tabular-nums">{clockLabel}</span>
                  <span style={{ color: 'var(--text-muted)', fontSize: 11 }} aria-hidden="true">
                    ·
                  </span>
                  <span className="os-location-pill">{headerLocationLabel}</span>
                </div>
              </div>

              <div className="os-header-right">
                <button
                  type="button"
                  id="btn-open-cmdk"
                  className="os-cmdk-trigger"
                  onClick={() => {
                    tactileFeedback.playTap('light');
                    setCommandPaletteOpen(true);
                  }}
                  title="Palette de commandes rapides (⌘K)"
                  aria-label="Ouvrir la palette de commandes rapides"
                >
                  <Command size={11} />
                  <kbd>⌘K</kbd>
                </button>

                <button
                  type="button"
                  id="btn-open-history"
                  className={`os-header-icon-btn ${historyOpen ? 'os-header-icon-btn--active' : ''}`}
                  onClick={() => {
                    tactileFeedback.playTap('light');
                    setHistoryOpen(true);
                  }}
                  title="Cartes épinglées et historique"
                  aria-label="Cartes épinglées et historique"
                >
                  <Bookmark size={14} />
                  {pinnedCards.length > 0 && (
                    <span className="os-header-badge" aria-hidden="true">
                      {pinnedCards.length}
                    </span>
                  )}
                </button>

                <button
                  type="button"
                  id="btn-open-apps"
                  className={`os-header-icon-btn ${connectedAppsOpen ? 'os-header-icon-btn--active' : ''}`}
                  onClick={handleOpenConnectedApps}
                  title="Apps connectées"
                  aria-label="Apps connectées"
                >
                  <Blocks size={14} />
                  {connectedAppsCount > 0 && (
                    <span className="os-header-badge" aria-hidden="true">
                      {connectedAppsCount}
                    </span>
                  )}
                </button>

                <button
                  type="button"
                  id="btn-open-autonomy"
                  className={`os-header-icon-btn ${autonomyOpen ? 'os-header-icon-btn--active' : ''}`}
                  onClick={() => handleOpenAutonomy('autonomy')}
                  title="Autonomie & Routines IA"
                  aria-label="Autonomie IA"
                >
                  <Sliders size={14} />
                  {pendingPermissionCount > 0 && (
                    <span className="os-header-amber-dot" aria-hidden="true" />
                  )}
                </button>

                <button
                  type="button"
                  id="btn-toggle-layout"
                  className="os-layout-btn"
                  onClick={handleToggleLayout}
                  title={layoutMode === 'wide' ? 'Format Compact' : 'Format Large'}
                  aria-label={layoutMode === 'wide' ? 'Passer en format compact' : 'Passer en format large'}
                >
                  {layoutMode === 'wide' ? <Minimize2 size={14} /> : <Maximize2 size={14} />}
                </button>

                <button
                  type="button"
                  id="btn-open-profile"
                  className="os-profile-btn"
                  onClick={() => {
                    tactileFeedback.playTap('light');
                    setProfileOpen(true);
                  }}
                  title="Profil et préférences"
                  aria-label="Ouvrir le profil et les préférences"
                >
                  <span>{userInitials}</span>
                  <span
                    className="os-profile-dot"
                    style={isLive ? undefined : { background: '#64748B' }}
                    aria-hidden="true"
                  />
                </button>
              </div>
            </header>

            {/* Viewport holding Proactive Pulse Strip + Master Deck + Compact Floating Ephemeral Card */}
            <div className="os-viewport">
              {proactivePulses.length > 0 && (
                <ProactivePulseStrip
                  pulses={proactivePulses}
                  busyPulseId={busyPulseId}
                  onActPulse={handleActPulse}
                  onSnoozePulse={handleSnoozePulse}
                  onDismissPulse={handleDismissPulse}
                  onOpenAutonomy={() => handleOpenAutonomy('autonomy')}
                />
              )}

              {masterDeck ? (
                <MasterDeck
                  deck={masterDeck}
                  spendingAnalytics={spendingAnalytics}
                  activeIndex={deckIndex}
                  onChangeIndex={handleChangeDeckIndex}
                  onControlSubscription={handleControlSubscription}
                  onOpenQuickPay={() => setQuickPayOpen(true)}
                  onTimelineAction={handleTimelineAction}
                  onToggleProject={handleToggleProject}
                  onAddProject={handleAddProject}
                  onSelectRadarMerchant={handleSelectRadarMerchant}
                  onTriggerIntent={(cmd) => void handleRunIntent(cmd)}
                  onQuickPayP2P={(recipient, amountMinor, memo) =>
                    void handleQuickPayP2P(recipient, amountMinor, memo)
                  }
                  onCreateVirtualCard={handleCreateVirtualCard}
                  onSplitTransaction={handleSplitTransaction}
                  onNotifyToast={(msg) => pushToast(msg)}
                  disableKeyboard={Boolean(
                    (!isPanoramic && ephemeral) ||
                      visionOpen ||
                      showOnboarding ||
                      profileOpen ||
                      connectedAppsOpen ||
                      autonomyOpen ||
                      authOpen ||
                      quickPayOpen ||
                      commandPaletteOpen ||
                      historyOpen ||
                      drawerOpen
                  )}
                />
              ) : (
                <div
                  style={{
                    flex: 1,
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'center',
                    color: 'var(--text-secondary)',
                    fontSize: 13,
                  }}
                >
                  Préparation de votre espace…
                </div>
              )}

              {/* Compact / <1024px Floating Ephemeral Liquid Card */}
              {!isPanoramic && ephemeral && (
                <EphemeralCardOverlay
                  card={ephemeral.card}
                  tier={ephemeral.tier}
                  latencyMs={ephemeral.latencyMs}
                  streaming={ephemeral.streaming}
                  mutating={mutating}
                  isPinned={isActiveEphemeralPinned}
                  onTogglePin={handleTogglePinCard}
                  onShareCard={handleShareActiveCard}
                  onResolvePermission={handleResolvePermission}
                  onMutateVoice={handleMutateVoice}
                  onDissolve={() => setEphemeral(null)}
                  handlers={ephemeralHandlers}
                />
              )}

              {/* Bottom-centered consumer confirmation toast pill (with optional 1-click Undo) */}
              {toast && (
                <div
                  role="status"
                  id="os-toast"
                  className={`os-toast ${toast.undoAuditId ? 'os-toast--actionable' : ''}`}
                >
                  <span className="os-toast-text">{toast.message}</span>
                  {toast.undoAuditId && (
                    <button
                      type="button"
                      id="btn-toast-undo"
                      className="os-toast-undo-btn"
                      onClick={() => {
                        const id = toast.undoAuditId;
                        setToast(null);
                        if (id) void handleUndoAudit(id);
                      }}
                    >
                      <RotateCcw size={11} />
                      <span>Annuler</span>
                    </button>
                  )}
                </div>
              )}
            </div>

            {/* Unified Multimodal Omni-Input Bar (with Hands-Free Voice Wake-Word) */}
            <OmniInputBar
              busy={intentBusy}
              recentCards={recentCards}
              pinnedCount={pinnedCards.length}
              showRecentInBar={!isPanoramic && !ephemeral}
              onOpenRecentCard={(entry) =>
                openEphemeralCard({
                  card: entry.card,
                  tier: entry.tier,
                  latencyMs: entry.latencyMs,
                })
              }
              onOpenHistory={() => setHistoryOpen(true)}
              onOpenRoutines={() => handleOpenAutonomy('routines')}
              onSubmitIntent={(cmd) => void handleRunIntent(cmd)}
              onOpenVision={() => setVisionOpen(true)}
            />
          </div>

          {/* Right Spatial Column (Dual-Pane Panoramic Desktop Mode >= 1024px) */}
          {isPanoramic && (
            <aside
              className="os-spatial-pane"
              id="panoramic-spatial-pane"
              aria-label="Espace Vivant"
            >
              {ephemeral ? (
                <EphemeralCardOverlay
                  embedded
                  card={ephemeral.card}
                  tier={ephemeral.tier}
                  latencyMs={ephemeral.latencyMs}
                  streaming={ephemeral.streaming}
                  mutating={mutating}
                  isPinned={isActiveEphemeralPinned}
                  onTogglePin={handleTogglePinCard}
                  onShareCard={handleShareActiveCard}
                  onResolvePermission={handleResolvePermission}
                  onMutateVoice={handleMutateVoice}
                  onDissolve={() => setEphemeral(null)}
                  handlers={ephemeralHandlers}
                />
              ) : (
                <PanoramicAmbientCanvas
                  recentCards={recentCards}
                  pinnedCards={pinnedCards}
                  routines={proactiveRoutines}
                  clockLabel={clockLabel}
                  locationLabel={headerLocationLabel}
                  onOpenRecentCard={(entry) =>
                    openEphemeralCard({
                      card: entry.card,
                      tier: entry.tier,
                      latencyMs: entry.latencyMs,
                    })
                  }
                  onRunIntent={(cmd) => void handleRunIntent(cmd)}
                  onOpenVision={() => setVisionOpen(true)}
                  onOpenRoutines={() => handleOpenAutonomy('routines')}
                  onOpenCommandPalette={() => setCommandPaletteOpen(true)}
                  onOpenHistory={() => setHistoryOpen(true)}
                />
              )}
            </aside>
          )}
        </div>

        {/* Minimal Welcome Onboarding */}
        {showOnboarding && (
          <OnboardingOverlay
            onLaunchIntent={(cmd) => void handleRunIntent(cmd)}
            onLaunchVision={() => setVisionOpen(true)}
            onDismiss={dismissOnboarding}
          />
        )}

        {/* L'Œil Full-Bleed Vision Viewfinder */}
        {visionOpen && (
          <VisionViewfinder
            onSelectScene={handleVisionScan}
            onClose={() => setVisionOpen(false)}
          />
        )}

        {/* Consumer Profile & Preferences Bottom Sheet */}
        <ProfileSettingsSheet
          open={profileOpen}
          onClose={() => setProfileOpen(false)}
          preferences={userPreferences}
          onSavePreferences={handleSavePreferences}
          authUser={activeUser}
          connectedAppsCount={connectedAppsCount}
          pendingPermissionsCount={pendingPermissionCount}
          onOpenAuth={handleOpenAuth}
          onOpenConnectedApps={handleOpenConnectedApps}
          onOpenAutonomy={() => handleOpenAutonomy('autonomy')}
          onOpenInspector={() => {
            setDrawerOpen(true);
            void refreshLedger();
          }}
          layoutMode={layoutMode}
          onToggleLayout={handleToggleLayout}
          isLiveBackend={isLive}
        />

        {/* Connected Apps Hub Sheet */}
        <ConnectedAppsSheet
          open={connectedAppsOpen}
          onClose={() => setConnectedAppsOpen(false)}
          servers={mcpServers}
          busyServerId={busyServerId}
          onToggleServer={handleToggleMcpServer}
          onQuickRunServer={handleQuickRunMcpServer}
          onRegisterServer={handleRegisterMcpServer}
        />

        {/* AI Autonomy, Permission Control & Proactive Routines Sheet */}
        <AutonomyCenterSheet
          open={autonomyOpen}
          initialTab={autonomyInitialTab}
          onClose={() => setAutonomyOpen(false)}
          policy={autonomyPolicy}
          pendingPermissions={pendingPermissions}
          auditLog={aiAuditLog}
          routines={proactiveRoutines}
          busyActionId={busyAutonomyActionId}
          busyRoutineId={busyRoutineId}
          onUpdateAutonomy={handleUpdateAutonomy}
          onResolvePermission={handleResolvePermission}
          onUndoAudit={handleUndoAudit}
          onToggleRoutine={handleToggleRoutine}
          onCreateRoutine={handleCreateRoutine}
          onRunRoutine={handleRunRoutine}
        />

        {/* Account, Passkeys & Sovereign Region Sheet */}
        <AuthAccountSheet
          open={authOpen}
          onClose={() => setAuthOpen(false)}
          user={activeUser}
          passkeys={authStatus?.passkeys ?? []}
          sessions={authStatus?.sessions ?? []}
          currentSessionId={authStatus?.active_session_id ?? null}
          onLogin={handleAuthLogin}
          onRegister={handleAuthRegister}
          onPasskeyLogin={handleAuthPasskeyLogin}
          onRegisterPasskey={handleAuthRegisterPasskey}
          onUpdateRegion={handleAuthUpdateRegion}
          onRevokeSession={handleAuthRevokeSession}
          onLogout={handleAuthLogout}
        />

        {/* Card History & Pinned Favorites Drawer */}
        <CardHistorySheet
          open={historyOpen}
          recentCards={recentCards}
          pinnedCards={pinnedCards}
          onClose={() => setHistoryOpen(false)}
          onOpenCard={(entry) =>
            openEphemeralCard({
              card: entry.card,
              tier: entry.tier,
              latencyMs: entry.latencyMs,
            })
          }
          onTogglePin={handleTogglePinCard}
          onShareEntry={async (card) => {
            await handleShareCard(card);
          }}
          onRemovePinned={handleRemovePinned}
        />

        {/* Single-Use Virtual Card Modal (for ActionChip-issued cards) */}
        {virtualCardModal && (
          <VirtualCardModal card={virtualCardModal} onClose={() => setVirtualCardModal(null)} />
        )}

        {/* Quick Pay P2P / QR / NFC Sheet */}
        {quickPayOpen && masterDeck && (
          <QuickPaySheet
            open={quickPayOpen}
            remainingMinor={masterDeck.vault_pay.remaining_to_live_minor}
            currency={masterDeck.vault_pay.currency}
            onQuickPayP2P={(recipient, amountMinor, memo) =>
              void handleQuickPayP2P(recipient, amountMinor, memo)
            }
            onTriggerIntent={(cmd) => void handleRunIntent(cmd)}
            onClose={() => setQuickPayOpen(false)}
          />
        )}
      </main>

      {/* Spotlight Keyboard Command Palette (⌘K / Ctrl+K) */}
      <CommandPalette
        open={commandPaletteOpen}
        isWide={layoutMode === 'wide'}
        pinnedCount={pinnedCards.length}
        onClose={() => setCommandPaletteOpen(false)}
        onSelectPillar={handleChangeDeckIndex}
        onRunIntent={(cmd) => void handleRunIntent(cmd)}
        onToggleLayout={handleToggleLayout}
        onOpenQuickPay={() => setQuickPayOpen(true)}
        onOpenVision={() => setVisionOpen(true)}
        onOpenRoutines={() => handleOpenAutonomy('routines')}
        onOpenHistory={() => setHistoryOpen(true)}
      />

      {/* Advanced Technical Diagnostic Drawer — Mounted ONLY when requested from ProfileSettingsSheet */}
      {drawerOpen && (
        <TelemetryDrawer
          open={drawerOpen}
          onClose={() => setDrawerOpen(false)}
          gatewayLive={gatewayLive}
          wsConnected={wsConnected}
          devicePubkeyHex={devicePubkeyHex}
          frames={frames}
          ledger={ledger}
          onRefreshLedger={refreshLedger}
        />
      )}
    </div>
  );
};

export default App;
