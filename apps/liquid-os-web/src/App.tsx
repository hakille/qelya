import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { ArrowLeft, X } from 'lucide-react';
import { QelyaMark } from './components/common/QelyaMark';
import { QelyaLivingOrb } from './components/common/QelyaLivingOrb';
import { VaultPayCard } from './components/master/VaultPayCard';
import { LivingTimelineCard } from './components/master/LivingTimelineCard';
import { ExecutionDeckCard } from './components/master/ExecutionDeckCard';
import { SpatialRadarCard } from './components/master/SpatialRadarCard';
import { QuickPaySheet } from './components/master/QuickPaySheet';
import { EphemeralCardOverlay } from './components/ephemeral/EphemeralCardOverlay';
import { OmniInputBar } from './components/omni/OmniInputBar';
import { VisionViewfinder } from './components/omni/VisionViewfinder';
import { VirtualCardModal } from './components/omni/VirtualCardModal';
import { SharedCardPage } from './components/share/SharedCardPage';
import {
  TimerSurface,
  playTimerCrystalChime,
  type TimerPreset,
} from './components/surfaces/TimerSurface';
import { MarketsSurface } from './components/surfaces/MarketsSurface';
import { NotesSurface } from './components/surfaces/NotesSurface';
import {
  apiAddProject,
  apiBootstrap,
  apiControlSubscription,
  apiCreateNote,
  apiCreateP2pChallenge,
  apiCreateSingleUseCard,
  apiDeleteNote,
  apiExecutePayment,
  apiGetNews,
  apiGetNotes,
  apiLedgerTransfer,
  apiMutateCard,
  apiResolvePermission,
  apiRunVision,
  apiShareCard,
  apiSpendingAnalytics,
  apiStreamIntent,
  apiTimelineAction,
  apiToggleProject,
  apiUpdateNote,
  liquidWs,
} from './lib/api';
import {
  extractNoteCaptureText,
  parseComparisonSplit,
  parseTimerDeltaSeconds,
  parseTimerIntent,
  type SplitSideTarget,
} from './lib/livingIntelligence';
import { buildNewsCardFromResponse, fallbackBootstrap } from './lib/offlineFallback';
import { tactileFeedback } from './lib/haptics';
import {
  loadPersistedNotes,
  loadPersistedState,
  savePersistedNotes,
  savePersistedPatch,
  type PersistedVaultOverrides,
} from './lib/persistence';
import {
  normalizeTone,
  type CardSchema,
  type MasterDeckState,
  type NewProjectPayload,
  type NoteRecord,
  type PaymentReceipt,
  type PermissionDecisionValue,
  type RadarMerchant,
  type RecentTransaction,
  type SingleUseVirtualCard,
  type SpendingAnalyticsResponse,
  type TimelineAddEventPayload,
  type TimerUiState,
  type VaultPayData,
  type VisionSceneId,
} from './lib/types';

// ============================================================================
// Active Materialized Surface State Model (v0.7.0 Zero-Chrome Intent Canvas)
// ============================================================================

type DomainSurfaceKind =
  | 'bank'
  | 'timeline'
  | 'projects'
  | 'nearby'
  | 'timer'
  | 'markets'
  | 'notes';

type SingleMaterializedSurface =
  | { kind: DomainSurfaceKind; prompt?: string; key: number }
  | {
      kind: 'generated';
      card: CardSchema;
      tier: string;
      latencyMs: number;
      streaming?: boolean;
      prompt?: string;
      key: number;
    };

type ActiveSurface =
  | { kind: 'empty' }
  | SingleMaterializedSurface
  | {
      kind: 'split';
      left: SingleMaterializedSurface;
      right: SingleMaterializedSurface;
      prompt?: string;
      key: number;
    };

interface BrowserSpeechRecognition {
  lang: string;
  interimResults: boolean;
  continuous: boolean;
  maxAlternatives: number;
  onresult:
    | ((event: {
        results: ArrayLike<{
          isFinal?: boolean;
          0?: { transcript?: string };
        }>;
      }) => void)
    | null;
  onerror: (() => void) | null;
  onend: (() => void) | null;
  start: () => void;
  stop: () => void;
}

// ============================================================================
// Vault Persistence Helpers
// ============================================================================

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
    extra_transactions: vault.recent_transactions
      .filter((t) => t.id !== 'tx-01' && t.id !== 'tx-02')
      .slice(0, 8),
  };
}

// ============================================================================
// Natural French & English Intent Router (v0.7.0 Living Intelligence)
// ============================================================================

type IntentRoute =
  | { type: 'dissolve' }
  | { type: 'domain'; surface: DomainSurfaceKind; noteCapture?: string }
  | { type: 'news' }
  | { type: 'gateway'; query: string };

function normalizeForRouting(input: string): string {
  return input
    .trim()
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[’']/g, "'")
    .replace(/[?!.,;:]+$/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}

function stripWakeWord(raw: string): string {
  return raw
    .trim()
    .replace(/^(?:dis|hey|ok|salut)?\s*(?:qelya|liquid(?:\s+cards)?)[\s,.:;-]*/i, '')
    .trim();
}

function classifyIntent(rawInput: string): IntentRoute {
  const trimmed = rawInput.trim();
  const norm = normalizeForRouting(trimmed);

  // 1. Dissolve / Clear back to the serene Living Orb void
  if (
    /^(efface|effacer|efface l'ecran|ferme|fermer|ferme tout|vide|vider|vide l'ecran|retour au calme|accueil|retour accueil|rien|nettoie|masque|clear|close|home|reset|nothing)$/.test(
      norm
    )
  ) {
    return { type: 'dissolve' };
  }

  // 2. Live Editorial News ("actualités", "news", "quoi de neuf") -> wired to GET /api/v1/news
  if (/\b(actualites?|news|actu|quoi de neuf|infos? du jour|titres du jour)\b/.test(norm)) {
    return { type: 'news' };
  }

  // 3. Explicit Live Generative Guards (Weather, Translator, Travel, Recipe, Calculator/FX, Wikipedia, Quiz)
  //    Evaluated BEFORE domain matching so "quel temps" never collides with "mon temps".
  if (
    norm.includes('meteo') ||
    norm.includes('quel temps') ||
    norm.includes('temps qu') ||
    norm.includes('weather') ||
    norm.includes('prevision')
  ) {
    return { type: 'gateway', query: trimmed };
  }

  if (
    /\b(traduis|traduire|traduction|translate)\b/.test(norm) ||
    /\b(voyage|week[- ]?end a|itineraire|sejour a|sejour au|sejour en|trip to)\b/.test(norm) ||
    /\b(recette|quoi cuisiner|cuisiner|idee repas|carbonara|thieboudienne|crepes)\b/.test(norm)
  ) {
    return { type: 'gateway', query: trimmed };
  }

  if (/^(calcul|calculatrice|calculator|calculette)$/.test(norm)) {
    return { type: 'gateway', query: '100 * 1.2' };
  }

  if (/^(teste[- ]moi|test[- ]moi)(\s+.*)?$/.test(norm)) {
    const rest = trimmed
      .replace(/^(?:teste[- ]moi|test[- ]moi)\s*(?:sur|en|de)?\s*/i, '')
      .trim();
    return { type: 'gateway', query: rest ? `quiz ${rest}` : 'quiz culture' };
  }

  if (
    norm.includes('quiz') ||
    norm.includes('quizz') ||
    norm.includes("c'est quoi") ||
    norm.includes('qui est') ||
    norm.includes('explique') ||
    norm.includes('pret ') ||
    norm.includes('credit ') ||
    /^[0-9+\-*/().,%\s×÷^]+$/.test(trimmed) ||
    /\d+\s*(€|eur|euros?|\$|usd|dollars?|£|gbp|chf|¥|jpy|xof|fcfa|cfa)\s*(en|to|->|vers|=)\s*/i.test(
      trimmed
    )
  ) {
    return { type: 'gateway', query: trimmed };
  }

  // 4. First-Class v0.7.0 Native Surfaces: Timer, Markets, Smart Notes
  if (/\b(minuteur|pomodoro|chrono|chronometre|timer|compte a rebours|stopwatch)\b/.test(norm)) {
    return { type: 'domain', surface: 'timer' };
  }

  if (
    /\b(bitcoin|btc|ethereum|eth|solana|sol|crypto|cryptos|marches?|bourse|cours du bitcoin|cours de l'or)\b/.test(
      norm
    )
  ) {
    return { type: 'domain', surface: 'markets' };
  }

  const capturedNote = extractNoteCaptureText(trimmed);
  if (
    capturedNote ||
    (/\b(mes notes|bloc[- ]?notes?|mes memos|notes?)\b/.test(norm) &&
      !norm.includes('note de') &&
      !norm.includes('note musicale'))
  ) {
    return { type: 'domain', surface: 'notes', noteCapture: capturedNote ?? undefined };
  }

  // 5. Explicit transactional actions go to the gateway (P2P pay, split, compare, subscription freeze/stop, parameterized booking)
  if (
    /^(payer|envoyer|virement|split|partager\s+\d|comparer)\b/.test(norm) ||
    /\b(abo|abonnement)\b.*\b(stop|gel|geler|freeze|plafond|annul|resili)\b/.test(norm) ||
    /\b(resto|restaurant)\b.*\d/.test(norm)
  ) {
    return { type: 'gateway', query: trimmed };
  }

  // 6. Domain Surface — Banque & Carte Titane (VaultPayCard)
  if (
    /\b(mon compte en banque|voir mon compte en banque|ma banque|banque|mon compte|compte bancaire|solde|mon solde|reste a vivre|argent|mon argent|budget|mon budget|ma carte|carte bancaire|carte titane|cb|abonnements?|mes abonnements|abo|depenses?|mes depenses|bank|my bank|my account|balance|spending|subscriptions?|my card|vault)\b/.test(
      norm
    )
  ) {
    return { type: 'domain', surface: 'bank' };
  }

  // 7. Domain Surface — Temps & Agenda (LivingTimelineCard)
  if (
    /\b(mon agenda|agenda|calendrier|mon calendrier|planning|mon planning|rendez[- ]vous|rdv|focus|mon temps|emploi du temps|my schedule|schedule|calendar|my calendar|appointments?)\b/.test(
      norm
    )
  ) {
    return { type: 'domain', surface: 'timeline' };
  }

  // 8. Domain Surface — Projets (ExecutionDeckCard)
  if (
    /\b(mes projets|projets?|mes taches|taches?|todo|to[- ]do|objectifs?|mes objectifs|my projects|projects?|my tasks|tasks?|goals?)\b/.test(
      norm
    )
  ) {
    return { type: 'domain', surface: 'projects' };
  }

  // 9. Domain Surface — Autour de moi (SpatialRadarCard)
  if (
    /\b(autour de moi|autour|lieux|cafes?|restaurants?|resto|la carte|carte|a proximite|proximite|proche|nearby|around me|places|map)\b/.test(
      norm
    )
  ) {
    return { type: 'domain', surface: 'nearby' };
  }

  // 10. Everything else routes to the SSE streaming intent gateway (with seamless fallback)
  return { type: 'gateway', query: trimmed };
}

function getSurfaceAuraKey(surface: ActiveSurface): string {
  if (surface.kind === 'generated') {
    const tone = normalizeTone(surface.card.tone);
    return `generated-${tone}`;
  }
  return surface.kind;
}

function surfaceHasWeather(surface: ActiveSurface): boolean {
  if (surface.kind === 'generated') {
    return surface.card.nodes.some((n) => 'WeatherWidget' in n);
  }
  return false;
}

// ============================================================================
// Root App (Keeps /card/:id Deep-Link Hydration Intact)
// ============================================================================

export const App: React.FC = () => {
  const sharedCardId = useMemo(() => {
    const match = window.location.pathname.match(/^\/card\/([^/]+)\/?$/);
    return match ? decodeURIComponent(match[1]) : null;
  }, []);

  if (sharedCardId) {
    return <SharedCardPage shareId={sharedCardId} />;
  }

  return <QelyaIntentShell />;
};

// ============================================================================
// Qelya v0.7.0 Zero-Chrome Pure Intent Shell ("Living Intelligence")
// ============================================================================

const QelyaIntentShell: React.FC = () => {
  // Pre-warmed masterDeck (immediately seeded from offlineFallback, seamlessly upgraded by live bootstrap)
  const [masterDeck, setMasterDeck] = useState<MasterDeckState>(() => {
    const persisted = loadPersistedState();
    const seeded = fallbackBootstrap().master_deck;
    return {
      ...seeded,
      vault_pay: applyVaultOverrides(seeded.vault_pay, persisted.vaultOverrides),
    };
  });
  const [spendingAnalytics, setSpendingAnalytics] = useState<SpendingAnalyticsResponse | null>(null);

  // Pure Empty Void on Launch — NOTHING materialized until summoned by user intent
  const [activeSurface, setActiveSurface] = useState<ActiveSurface>({ kind: 'empty' });
  const [surfaceHistory, setSurfaceHistory] = useState<ActiveSurface[]>([]);
  const [dissolving, setDissolving] = useState(false);

  const [intentBusy, setIntentBusy] = useState(false);
  const [streamStageLabel, setStreamStageLabel] = useState<string | null>(null);
  const [mutating, setMutating] = useState(false);

  // v0.7.0 Interactive Surfaces State: Timer, Markets, Persistent Smart Notes
  const [timerState, setTimerState] = useState<TimerUiState>({
    label: 'Minuteur 5 min',
    totalSeconds: 300,
    remainingSeconds: 300,
    elapsedSeconds: 0,
    isRunning: false,
    isStopwatch: false,
    completed: false,
  });
  const [marketsCurrency, setMarketsCurrency] = useState<'EUR' | 'USD'>(
    () => loadPersistedState().marketsCurrency ?? 'EUR'
  );
  const [marketsRefreshSeq, setMarketsRefreshSeq] = useState(0);
  const [notes, setNotes] = useState<NoteRecord[]>(() => loadPersistedNotes());

  // Contextual sub-sheets invoked strictly from L'Œil or inside materialized Bank/Generated surfaces
  const [visionOpen, setVisionOpen] = useState(false);
  const [quickPayOpen, setQuickPayOpen] = useState(false);
  const [virtualCardModal, setVirtualCardModal] = useState<SingleUseVirtualCard | null>(null);

  // Shared Web Speech API (fr-FR) state driving both QelyaLivingOrb and OmniInputBar Mic
  const [voiceListening, setVoiceListening] = useState(false);
  const [voiceInterim, setVoiceInterim] = useState('');
  const recognitionRef = useRef<BrowserSpeechRecognition | null>(null);

  const [toastMessage, setToastMessage] = useState<string | null>(null);
  const toastTimerRef = useRef<number | null>(null);
  const surfaceSeqRef = useRef<number>(1);
  const handleRunIntentRef = useRef<(command: string) => Promise<void>>(async () => {});

  const pushToast = useCallback((msg: string) => {
    if (toastTimerRef.current !== null) {
      window.clearTimeout(toastTimerRef.current);
      toastTimerRef.current = null;
    }
    setToastMessage(msg);
    toastTimerRef.current = window.setTimeout(() => {
      setToastMessage((prev) => (prev === msg ? null : prev));
      toastTimerRef.current = null;
    }, 2800);
  }, []);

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

  // Silently hydrate live data & notes on mount so summoned surfaces appear instantaneously
  useEffect(() => {
    let mounted = true;
    liquidWs.connect();

    const hydrate = async () => {
      const [boot, notesRes] = await Promise.all([apiBootstrap(), apiGetNotes()]);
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

      if (notesRes.live && notesRes.data.notes.length > 0) {
        setNotes(notesRes.data.notes);
      }
    };

    void hydrate();

    return () => {
      mounted = false;
      if (toastTimerRef.current !== null) {
        window.clearTimeout(toastTimerRef.current);
      }
      if (recognitionRef.current) {
        try {
          recognitionRef.current.stop();
        } catch {
          // Ignore unmount speech stop errors
        }
        recognitionRef.current = null;
      }
    };
  }, [refreshSpendingAnalytics]);

  // Live 1-second Timer / Stopwatch Ticker with Web Audio Crystal Chime on Completion
  useEffect(() => {
    if (!timerState.isRunning) return;
    const id = window.setInterval(() => {
      setTimerState((prev) => {
        if (!prev.isRunning) return prev;
        if (prev.isStopwatch) {
          return { ...prev, elapsedSeconds: prev.elapsedSeconds + 1 };
        }
        if (prev.remainingSeconds <= 1) {
          playTimerCrystalChime();
          tactileFeedback.playSuccessPop();
          pushToast(`${prev.label} terminé`);
          return {
            ...prev,
            remainingSeconds: 0,
            isRunning: false,
            completed: true,
          };
        }
        return {
          ...prev,
          remainingSeconds: prev.remainingSeconds - 1,
        };
      });
    }, 1000);
    return () => window.clearInterval(id);
  }, [timerState.isRunning, pushToast]);

  // Timer Actions
  const handleToggleTimer = useCallback(() => {
    setTimerState((prev) => {
      if (prev.completed && !prev.isStopwatch) {
        return {
          ...prev,
          remainingSeconds: prev.totalSeconds,
          completed: false,
          isRunning: true,
        };
      }
      return { ...prev, isRunning: !prev.isRunning };
    });
  }, []);

  const handleResetTimer = useCallback(() => {
    setTimerState((prev) => ({
      ...prev,
      remainingSeconds: prev.totalSeconds,
      elapsedSeconds: 0,
      isRunning: false,
      completed: false,
    }));
  }, []);

  const handleAddTimerSeconds = useCallback((deltaSeconds: number) => {
    setTimerState((prev) => {
      if (prev.isStopwatch) return prev;
      const nextRemaining = Math.max(5, prev.remainingSeconds + deltaSeconds);
      const nextTotal = Math.max(prev.totalSeconds, nextRemaining);
      return {
        ...prev,
        totalSeconds: nextTotal,
        remainingSeconds: nextRemaining,
        completed: false,
      };
    });
  }, []);

  const handleSelectTimerPreset = useCallback((preset: TimerPreset) => {
    setTimerState({
      label: preset.title,
      totalSeconds: preset.seconds,
      remainingSeconds: preset.seconds,
      elapsedSeconds: 0,
      isRunning: Boolean(preset.isStopwatch),
      isStopwatch: Boolean(preset.isStopwatch),
      completed: false,
    });
  }, []);

  // Markets Currency Preference
  const handleChangeMarketsCurrency = useCallback((currency: 'EUR' | 'USD') => {
    setMarketsCurrency(currency);
    savePersistedPatch({ marketsCurrency: currency });
  }, []);

  // Smart Notes CRUD (instant localStorage persistence + silent /api/v1/notes sync)
  const handleAddNote = useCallback(
    async (text: string) => {
      const clean = text.trim();
      if (!clean) return;
      const now = new Date().toISOString();
      const optimisticId = `note_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 5)}`;
      const optimisticNote: NoteRecord = {
        id: optimisticId,
        text: clean,
        done: false,
        pinned: false,
        created_at: now,
        updated_at: now,
      };
      setNotes((prev) => {
        const next = [optimisticNote, ...prev];
        savePersistedNotes(next);
        return next;
      });
      pushToast('Note enregistrée');
      const res = await apiCreateNote(clean, false);
      if (res.live && res.data.notes.length > 0) {
        setNotes(res.data.notes);
      }
    },
    [pushToast]
  );

  const handleToggleNoteDone = useCallback((id: string) => {
    let targetDone = false;
    setNotes((prev) => {
      const next = prev.map((n) => {
        if (n.id !== id) return n;
        targetDone = !n.done;
        return { ...n, done: targetDone, updated_at: new Date().toISOString() };
      });
      savePersistedNotes(next);
      return next;
    });
    void apiUpdateNote(id, { done: targetDone });
  }, []);

  const handleToggleNotePin = useCallback((id: string) => {
    let targetPinned = false;
    setNotes((prev) => {
      const next = prev.map((n) => {
        if (n.id !== id) return n;
        targetPinned = !n.pinned;
        return { ...n, pinned: targetPinned, updated_at: new Date().toISOString() };
      });
      savePersistedNotes(next);
      return next;
    });
    void apiUpdateNote(id, { pinned: targetPinned });
  }, []);

  const handleDeleteNote = useCallback(
    (id: string) => {
      setNotes((prev) => {
        const next = prev.filter((n) => n.id !== id);
        savePersistedNotes(next);
        return next;
      });
      pushToast('Note supprimée');
      void apiDeleteNote(id);
    },
    [pushToast]
  );

  // Surface Navigation Helpers (Push, Back, Smooth Dissolve to Empty Void)
  const materializeSurface = useCallback((nextSurface: ActiveSurface) => {
    setDissolving(false);
    setActiveSurface((prev) => {
      if (prev.kind !== 'empty' && nextSurface.kind !== 'empty') {
        const isSameDomain =
          prev.kind !== 'generated' &&
          prev.kind !== 'split' &&
          prev.kind === nextSurface.kind;
        const isSameStreamingReplacement =
          prev.kind === 'generated' &&
          nextSurface.kind === 'generated' &&
          Boolean(prev.streaming);
        if (!isSameDomain && !isSameStreamingReplacement) {
          setSurfaceHistory((hist) => [...hist.slice(-9), prev]);
        }
      }
      return nextSurface;
    });
  }, []);

  const dissolveToVoid = useCallback(() => {
    if (activeSurface.kind === 'empty') return;
    tactileFeedback.playTap('light');
    setDissolving(true);
    window.setTimeout(() => {
      setActiveSurface({ kind: 'empty' });
      setSurfaceHistory([]);
      setDissolving(false);
    }, 190);
  }, [activeSurface.kind]);

  const navigateBackSurface = useCallback(() => {
    tactileFeedback.playTap('light');
    setSurfaceHistory((hist) => {
      if (hist.length === 0) {
        setActiveSurface({ kind: 'empty' });
        return [];
      }
      const previous = hist[hist.length - 1];
      setActiveSurface({ ...previous, key: ++surfaceSeqRef.current } as ActiveSurface);
      return hist.slice(0, -1);
    });
  }, []);

  // Escape key dissolves active surface cleanly back to the Living Orb void
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (
        e.key === 'Escape' &&
        activeSurface.kind !== 'empty' &&
        !visionOpen &&
        !quickPayOpen &&
        !virtualCardModal
      ) {
        dissolveToVoid();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [activeSurface.kind, dissolveToVoid, quickPayOpen, virtualCardModal, visionOpen]);

  // Shared French Web Speech API Dictation (Orb + Bottom Dock Mic)
  const stopVoiceListening = useCallback(() => {
    if (recognitionRef.current) {
      try {
        recognitionRef.current.stop();
      } catch {
        // Ignore stop errors
      }
      recognitionRef.current = null;
    }
    setVoiceListening(false);
    setVoiceInterim('');
  }, []);

  const toggleVoiceListening = useCallback(() => {
    if (intentBusy) return;
    if (voiceListening) {
      stopVoiceListening();
      return;
    }

    setVoiceInterim('');
    setVoiceListening(true);

    const w = window as unknown as {
      SpeechRecognition?: new () => BrowserSpeechRecognition;
      webkitSpeechRecognition?: new () => BrowserSpeechRecognition;
    };
    const SR = w.SpeechRecognition || w.webkitSpeechRecognition;

    if (!SR) {
      const inputEl = document.getElementById('omni-intent-input') as HTMLInputElement | null;
      inputEl?.focus();
      return;
    }

    try {
      const rec = new SR();
      rec.lang = 'fr-FR';
      rec.interimResults = true;
      rec.continuous = false;
      rec.maxAlternatives = 1;

      rec.onresult = (event) => {
        let interimText = '';
        let finalText = '';
        for (let i = 0; i < event.results.length; i += 1) {
          const res = event.results[i];
          const text = res?.[0]?.transcript ?? '';
          if (res?.isFinal) {
            finalText += text;
          } else {
            interimText += text;
          }
        }
        if (interimText.trim()) {
          setVoiceInterim(interimText.trim());
        }
        const cleanedFinal = stripWakeWord(finalText);
        if (cleanedFinal) {
          setVoiceInterim('');
          setVoiceListening(false);
          recognitionRef.current = null;
          tactileFeedback.playSuccessPop();
          void handleRunIntentRef.current(cleanedFinal);
        }
      };

      rec.onerror = () => {
        setVoiceListening(false);
        setVoiceInterim('');
        recognitionRef.current = null;
      };

      rec.onend = () => {
        setVoiceListening(false);
        recognitionRef.current = null;
      };

      recognitionRef.current = rec;
      rec.start();
    } catch {
      setVoiceListening(false);
      recognitionRef.current = null;
    }
  }, [intentBusy, stopVoiceListening, voiceListening]);

  // ============================================================================
  // Domain & Generated Surface Action Handlers
  // ============================================================================

  const handleControlSubscription = useCallback(
    async (subId: string, status: 'active' | 'frozen' | 'capped', limitMinor?: number) => {
      const res = await apiControlSubscription(subId, status, limitMinor);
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
      setMasterDeck((prev) => ({ ...prev, living_timeline: res.data.living_timeline }));
      pushToast(
        action === 'notify_contact'
          ? 'Message envoyé en un geste'
          : action === 'shift_15m'
            ? 'Rendez-vous décalé de +15 min'
            : 'Ajouté à votre agenda'
      );
    },
    [pushToast]
  );

  const handleToggleProject = useCallback(async (projectId: string) => {
    const res = await apiToggleProject(projectId);
    setMasterDeck((prev) => ({ ...prev, execution_deck: res.data.execution_deck }));
  }, []);

  const handleAddProject = useCallback(
    async (payload: NewProjectPayload) => {
      const res = await apiAddProject(payload);
      setMasterDeck((prev) => ({ ...prev, execution_deck: res.data.execution_deck }));
      pushToast('Projet ajouté');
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
      pushToast(`Carte éphémère prête · ${merchantName}`);
      return res.data.virtual_card;
    },
    [pushToast]
  );

  const handleShareActiveCard = useCallback(async () => {
    if (activeSurface.kind !== 'generated') return null;
    const res = await apiShareCard(activeSurface.card, false);
    const fullUrl = `${window.location.origin}${res.data.share_url}`;
    void navigator.clipboard?.writeText(fullUrl).catch(() => {});
    pushToast('Lien de partage copié');
    return res.data;
  }, [activeSurface, pushToast]);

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
        setMasterDeck(trf.data.master_deck);
        persistVaultState(trf.data.master_deck);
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
      setMasterDeck(res.data.master_deck);
      persistVaultState(res.data.master_deck);
      pushToast(`Reçu ${res.data.receipt.merchant_name} enregistré`);
      return res.data.receipt;
    },
    [persistVaultState, pushToast]
  );

  const handleQuickPayP2P = useCallback(
    async (recipient: string, amountMinor: number, memo?: string) => {
      setIntentBusy(true);
      try {
        const res = await apiCreateP2pChallenge(recipient, amountMinor, memo);
        materializeSurface({
          kind: 'generated',
          card: res.data.card,
          tier: 'Instantané',
          latencyMs: 12,
          prompt: `Envoyer ${(amountMinor / 100).toFixed(2).replace('.', ',')} € à ${recipient}`,
          key: ++surfaceSeqRef.current,
        });
      } finally {
        setIntentBusy(false);
      }
    },
    [materializeSurface]
  );

  const handleMutateVoice = useCallback(
    async (voiceCommand: string) => {
      if (activeSurface.kind !== 'generated') return;
      setMutating(true);
      try {
        const res = await apiMutateCard(
          activeSurface.card.card_id,
          voiceCommand,
          activeSurface.card
        );
        setActiveSurface((prev) =>
          prev.kind === 'generated'
            ? {
                ...prev,
                card: res.data.card,
                latencyMs: res.data.latency_ms,
              }
            : prev
        );
      } finally {
        setMutating(false);
      }
    },
    [activeSurface]
  );

  const handleResolvePermission = useCallback(
    async (requestId: string, decision: PermissionDecisionValue) => {
      try {
        const res = await apiResolvePermission(requestId, decision);
        if (res.data.master_deck) {
          setMasterDeck(res.data.master_deck);
        }
        if (res.data.card) {
          setActiveSurface((prev) =>
            prev.kind === 'generated'
              ? { ...prev, card: res.data.card, latencyMs: 14 }
              : {
                  kind: 'generated',
                  card: res.data.card,
                  tier: 'En direct',
                  latencyMs: 14,
                  key: ++surfaceSeqRef.current,
                }
          );
        }
        pushToast(decision === 'deny' ? 'Action refusée' : 'Action confirmée');
      } catch {
        pushToast('Impossible de traiter cette demande');
      }
    },
    [pushToast]
  );

  // L'Œil Vision Scan -> Progressive Materialization directly into the center canvas
  const handleVisionScan = useCallback(
    async (scene: VisionSceneId, note?: string) => {
      setVisionOpen(false);
      materializeSurface({
        kind: 'generated',
        card: {
          card_id: 999001,
          title: 'L’Œil · Analyse en cours',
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
        tier: 'L’Œil',
        latencyMs: 38,
        streaming: true,
        prompt: 'L’Œil · Analyse visuelle',
        key: ++surfaceSeqRef.current,
      });

      const res = await apiRunVision(scene, note);
      window.setTimeout(() => {
        materializeSurface({
          kind: 'generated',
          card: res.data.card,
          tier: 'L’Œil',
          latencyMs: res.data.latency_ms,
          streaming: false,
          prompt: note ? `L’Œil · ${note}` : 'L’Œil · Analyse visuelle',
          key: ++surfaceSeqRef.current,
        });
      }, 200);
    },
    [materializeSurface]
  );

  // Synchronize OptionSelector choice with VerifiedPayTrigger inside a generated surface
  const handleSelectOption = useCallback(
    (_optId: string, priceMinor?: number | null, title?: string) => {
      if (typeof priceMinor !== 'number') return;
      setActiveSurface((prev) => {
        if (prev.kind !== 'generated') return prev;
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
    },
    []
  );

  // Helper to resolve one side of a Side-by-Side Comparison Split
  const resolveSplitTarget = useCallback(
    async (target: SplitSideTarget): Promise<SingleMaterializedSurface> => {
      if (target.kind === 'domain') {
        return { kind: target.surface, key: ++surfaceSeqRef.current };
      }
      const res = await apiStreamIntent(target.query);
      return {
        kind: 'generated',
        card: res.data.card,
        tier: res.data.tier,
        latencyMs: res.data.latency_ms,
        prompt: target.query,
        key: ++surfaceSeqRef.current,
      };
    },
    []
  );

  // ============================================================================
  // Contextual Follow-Ups on Active Surface (v0.7.0 Living Intelligence)
  // ============================================================================

  const tryContextualFollowUp = useCallback(
    async (trimmed: string): Promise<boolean> => {
      const norm = normalizeForRouting(trimmed);

      // A. Active Timer follow-ups ("ajoute 2 min", "pause", "reprends", "reset")
      if (activeSurface.kind === 'timer') {
        if (/^(pause|mets en pause|stop|arrete)$/.test(norm)) {
          setTimerState((prev) => ({ ...prev, isRunning: false }));
          pushToast('Minuteur en pause');
          return true;
        }
        if (/^(reprends|reprendre|continue|demarre|lance|play|start)$/.test(norm)) {
          setTimerState((prev) => ({ ...prev, isRunning: true, completed: false }));
          pushToast('Minuteur relancé');
          return true;
        }
        if (/^(reinitialise|recommence|remets a zero|zero)$/.test(norm)) {
          handleResetTimer();
          pushToast('Minuteur réinitialisé');
          return true;
        }
        if (/\b(ajoute|rajoute|plus|retire|enleve)\b|^[+-]\s*\d/.test(norm)) {
          const delta = parseTimerDeltaSeconds(trimmed);
          if (delta !== null) {
            handleAddTimerSeconds(delta);
            const absMin = Math.round(Math.abs(delta) / 60);
            const label =
              Math.abs(delta) >= 60 && delta % 60 === 0
                ? `${delta > 0 ? '+' : '−'}${absMin} min`
                : `${delta > 0 ? '+' : '−'}${Math.abs(delta)} s`;
            pushToast(`Minuteur ajusté (${label})`);
            return true;
          }
        }
      }

      // B. Active Markets follow-ups ("en USD", "en dollars", "en EUR", "actualise")
      if (activeSurface.kind === 'markets') {
        if (/^(?:en\s+)?(usd|dollars?|\$)$/.test(norm)) {
          handleChangeMarketsCurrency('USD');
          pushToast('Affichage en dollars (USD)');
          return true;
        }
        if (/^(?:en\s+)?(eur|euros?|€)$/.test(norm)) {
          handleChangeMarketsCurrency('EUR');
          pushToast('Affichage en euros (EUR)');
          return true;
        }
        if (/^(actualise|rafraichis|refresh|mets a jour)$/.test(norm)) {
          setMarketsRefreshSeq((s) => s + 1);
          pushToast('Actualisation des cours…');
          return true;
        }
      }

      // C. Active Bank follow-ups ("gèle Netflix", "dégèle iCloud", "plafonne Spotify à 15€")
      if (activeSurface.kind === 'bank') {
        const subMatch = masterDeck.vault_pay.subscriptions.find((sub) => {
          const firstWord = normalizeForRouting(sub.merchant_name).split(' ')[0];
          return firstWord.length >= 3 && norm.includes(firstWord);
        });
        if (subMatch) {
          if (/\b(gele|geler|freeze|bloque|bloquer|stop|coupe)\b/.test(norm)) {
            await handleControlSubscription(subMatch.id, 'frozen');
            return true;
          }
          if (/\b(degele|degeler|reactive|reactiver|active|activer|debloque)\b/.test(norm)) {
            await handleControlSubscription(subMatch.id, 'active');
            return true;
          }
          if (/\b(plafonne|plafonner|plafond|limite)\b/.test(norm)) {
            const num = trimmed.match(/(\d+(?:[.,]\d{1,2})?)/);
            const limitMinor = num ? Math.round(parseFloat(num[1].replace(',', '.')) * 100) : subMatch.amount_minor;
            await handleControlSubscription(subMatch.id, 'capped', limitMinor);
            return true;
          }
        }
      }

      // D. Active Notes follow-ups ("ajoute acheter du pain", "ajouter ...")
      if (activeSurface.kind === 'notes') {
        const addMatch = trimmed.match(/^(?:ajoute|ajouter|rajoute|nouvelle note)\s*[:\-]?\s*(.+)$/i);
        if (addMatch && addMatch[1]?.trim()) {
          await handleAddNote(addMatch[1].trim());
          return true;
        }
      }

      // E. Active Weather follow-ups ("et à Tokyo ?", "et Lyon ?", "demain à Dakar ?")
      if (surfaceHasWeather(activeSurface)) {
        const followCityMatch = trimmed.match(
          /^(?:et\s+(?:a|à|au|en|sur|pour)?\s*|plut[oô]t\s+(?:a|à)?\s*|demain\s+(?:a|à)?\s*|à\s+|a\s+)([A-Za-zÀ-ÿ][A-Za-zÀ-ÿ\s-]{1,28})\??$/i
        );
        if (followCityMatch && followCityMatch[1]) {
          const city = followCityMatch[1].trim();
          const cityNorm = normalizeForRouting(city);
          if (!/\b(banque|notes|marches|minuteur|agenda|projets|usd|eur)\b/.test(cityNorm)) {
            setIntentBusy(true);
            setStreamStageLabel('Données en direct…');
            try {
              const res = await apiStreamIntent(`météo ${city}`, {
                onStage: (ev) => {
                  if (ev.stage !== 'ready') setStreamStageLabel(ev.label);
                },
              });
              materializeSurface({
                kind: 'generated',
                card: res.data.card,
                tier: res.data.tier,
                latencyMs: res.data.latency_ms,
                prompt: trimmed,
                key: ++surfaceSeqRef.current,
              });
            } finally {
              setIntentBusy(false);
              setStreamStageLabel(null);
            }
            return true;
          }
        }
      }

      return false;
    },
    [
      activeSurface,
      handleAddNote,
      handleAddTimerSeconds,
      handleChangeMarketsCurrency,
      handleControlSubscription,
      handleResetTimer,
      masterDeck.vault_pay.subscriptions,
      materializeSurface,
      pushToast,
    ]
  );

  // ============================================================================
  // Unified Intent Execution Engine (SSE Streaming + Native Surfaces + Split)
  // ============================================================================

  const handleRunIntent = useCallback(
    async (command: string) => {
      const trimmed = stripWakeWord(command);
      if (!trimmed) return;
      const lower = trimmed.toLowerCase();

      // 0. Quick copy chip ("copy:<text>")
      if (lower.startsWith('copy:')) {
        const textToCopy = trimmed.slice('copy:'.length).trim();
        if (textToCopy) {
          void navigator.clipboard?.writeText(textToCopy).catch(() => {});
          pushToast('Traduction copiée');
        }
        return;
      }

      // 1. Structured timeline:add:<title>:<hh>:<mm>:<location>
      if (trimmed === 'timeline_add_keynote' || lower.startsWith('timeline:add:')) {
        let title = 'Exposition Design Contemporain';
        let timeLabel = '19:00';
        let location = 'Station F · Paris 13e';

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
        materializeSurface({
          kind: 'timeline',
          prompt: `Agenda · ${title}`,
          key: ++surfaceSeqRef.current,
        });
        return;
      }

      // 2. Structured timeline:shift / timeline:notify
      if (lower.startsWith('timeline:shift:')) {
        const eventId = trimmed.slice('timeline:shift:'.length).trim();
        if (eventId) {
          await handleTimelineAction(eventId, 'shift_15m');
          materializeSurface({
            kind: 'timeline',
            prompt: 'Mon agenda',
            key: ++surfaceSeqRef.current,
          });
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

      // 4. Structured subscription controls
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

      // 5. Structured share / dismiss / archive / price_alert
      if (lower.startsWith('share:')) {
        await handleShareActiveCard();
        return;
      }
      if (lower.startsWith('dismiss:') || lower.startsWith('archive:')) {
        dissolveToVoid();
        if (lower.startsWith('archive:')) {
          pushToast('Reçu enregistré dans votre espace Banque');
        }
        return;
      }
      if (lower.startsWith('price_alert:')) {
        pushToast('Alerte baisse de prix activée sur ce produit');
        return;
      }

      // 6. Contextual Follow-Ups on Active Surface (Weather, Timer, Markets, Bank, Notes)
      if (await tryContextualFollowUp(trimmed)) {
        return;
      }

      // 7. In-place voice-mutation chips when a generated surface is open
      const isInPlaceMutation =
        activeSurface.kind === 'generated' &&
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

      // 8. Natural Side-by-Side Comparison Split ("compare météo Paris et Tokyo", "banque et notes")
      const splitRequest = parseComparisonSplit(trimmed);
      if (splitRequest) {
        setIntentBusy(true);
        setStreamStageLabel('Composition de la comparaison…');
        try {
          const [left, right] = await Promise.all([
            resolveSplitTarget(splitRequest.left),
            resolveSplitTarget(splitRequest.right),
          ]);
          materializeSurface({
            kind: 'split',
            left,
            right,
            prompt: trimmed,
            key: ++surfaceSeqRef.current,
          });
        } finally {
          setIntentBusy(false);
          setStreamStageLabel(null);
        }
        return;
      }

      // 9. Pure Intent-First Classification
      const route = classifyIntent(trimmed);

      if (route.type === 'dissolve') {
        dissolveToVoid();
        return;
      }

      if (route.type === 'domain') {
        tactileFeedback.playTap('light');

        if (route.surface === 'timer') {
          const parsed = parseTimerIntent(trimmed);
          setTimerState({
            label: parsed.label,
            totalSeconds: parsed.durationSeconds,
            remainingSeconds: parsed.durationSeconds,
            elapsedSeconds: 0,
            isRunning: parsed.autoStart,
            isStopwatch: parsed.isStopwatch,
            completed: false,
          });
        } else if (route.surface === 'notes' && route.noteCapture) {
          await handleAddNote(route.noteCapture);
        }

        materializeSurface({
          kind: route.surface,
          prompt: trimmed,
          key: ++surfaceSeqRef.current,
        });
        return;
      }

      if (route.type === 'news') {
        setIntentBusy(true);
        setStreamStageLabel('Données en direct…');
        try {
          const newsRes = await apiGetNews();
          setStreamStageLabel('Composition de l’interface…');
          const newsCard = buildNewsCardFromResponse(newsRes.data);
          materializeSurface({
            kind: 'generated',
            card: newsCard,
            tier: newsRes.data.live ? 'En direct' : 'Instantané',
            latencyMs: 18,
            prompt: trimmed,
            key: ++surfaceSeqRef.current,
          });
        } finally {
          setIntentBusy(false);
          setStreamStageLabel(null);
        }
        return;
      }

      // 10. Real SSE Streaming Intent Execution (POST /api/v1/stream/intent with seamless fallback)
      setIntentBusy(true);
      setStreamStageLabel('Analyse de votre intention…');
      try {
        const activeCardId =
          activeSurface.kind === 'generated' ? activeSurface.card.card_id : undefined;

        const res = await apiStreamIntent(route.query, {
          activeCardId,
          onStage: (event) => {
            if (event.stage !== 'ready') {
              setStreamStageLabel(event.label);
            }
          },
        });

        const directive = res.data.surface_directive;
        const meta = res.data.surface_meta;

        if (directive === 'clear') {
          dissolveToVoid();
          return;
        }

        if (directive === 'timer') {
          const parsed = parseTimerIntent(trimmed);
          const duration =
            typeof meta?.duration_seconds === 'number' ? meta.duration_seconds : parsed.durationSeconds;
          const isStopwatch =
            typeof meta?.is_stopwatch === 'boolean' ? meta.is_stopwatch : parsed.isStopwatch;
          setTimerState({
            label: meta?.label || parsed.label,
            totalSeconds: duration,
            remainingSeconds: duration,
            elapsedSeconds: 0,
            isRunning: true,
            isStopwatch,
            completed: false,
          });
          materializeSurface({
            kind: 'timer',
            prompt: trimmed,
            key: ++surfaceSeqRef.current,
          });
          return;
        }

        if (directive === 'notes') {
          if (meta?.created_note_text) {
            const notesRes = await apiGetNotes();
            if (notesRes.live && notesRes.data.notes.length > 0) {
              setNotes(notesRes.data.notes);
            } else {
              await handleAddNote(meta.created_note_text);
            }
          }
          materializeSurface({
            kind: 'notes',
            prompt: trimmed,
            key: ++surfaceSeqRef.current,
          });
          return;
        }

        if (
          directive === 'bank' ||
          directive === 'timeline' ||
          directive === 'projects' ||
          directive === 'nearby' ||
          directive === 'markets'
        ) {
          materializeSurface({
            kind: directive,
            prompt: trimmed,
            key: ++surfaceSeqRef.current,
          });
          return;
        }

        materializeSurface({
          kind: 'generated',
          card: res.data.card,
          tier: res.data.tier,
          latencyMs: res.data.latency_ms,
          prompt: trimmed,
          key: ++surfaceSeqRef.current,
        });
      } finally {
        setIntentBusy(false);
        setStreamStageLabel(null);
      }
    },
    [
      activeSurface,
      dissolveToVoid,
      handleAddNote,
      handleControlSubscription,
      handleCreateVirtualCard,
      handleMutateVoice,
      handleShareActiveCard,
      handleTimelineAction,
      materializeSurface,
      pushToast,
      resolveSplitTarget,
      tryContextualFollowUp,
    ]
  );

  handleRunIntentRef.current = handleRunIntent;

  const handleSplitTransaction = useCallback(
    (tx: RecentTransaction) => {
      void handleRunIntent('split ' + (tx.amount_minor / 100).toFixed(2) + ' 2');
    },
    [handleRunIntent]
  );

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

  const generatedHandlers = useMemo(
    () => ({
      onExecutePayment: handleExecutePayment,
      onControlSubscription: handleControlSubscription,
      onCreateVirtualCard: handleCreateVirtualCard,
      onVirtualCardCreated: (card: SingleUseVirtualCard) =>
        pushToast(`Carte éphémère prête · ${card.merchant_name}`),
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

  // Reusable renderer for any single materialized surface (used in solo & side-by-side split)
  const renderSingleSurface = (surface: SingleMaterializedSurface) => {
    switch (surface.kind) {
      case 'bank':
        return (
          <VaultPayCard
            data={masterDeck.vault_pay}
            spendingAnalytics={spendingAnalytics}
            onControlSubscription={handleControlSubscription}
            onOpenQuickPay={() => setQuickPayOpen(true)}
            onQuickPayP2P={(recipient, amountMinor, memo) =>
              void handleQuickPayP2P(recipient, amountMinor, memo)
            }
            onCreateVirtualCard={handleCreateVirtualCard}
            onSplitTransaction={handleSplitTransaction}
            onTriggerIntent={(cmd) => void handleRunIntent(cmd)}
            onNotifyToast={(msg) => pushToast(msg)}
          />
        );
      case 'timeline':
        return (
          <LivingTimelineCard
            data={masterDeck.living_timeline}
            onTimelineAction={handleTimelineAction}
            onTriggerIntent={(cmd) => void handleRunIntent(cmd)}
          />
        );
      case 'projects':
        return (
          <ExecutionDeckCard
            data={masterDeck.execution_deck}
            onToggleProject={handleToggleProject}
            onAddProject={handleAddProject}
            onTriggerIntent={(cmd) => void handleRunIntent(cmd)}
          />
        );
      case 'nearby':
        return (
          <SpatialRadarCard
            data={masterDeck.spatial_radar}
            onTriggerIntent={(cmd) => void handleRunIntent(cmd)}
            onSelectMerchant={handleSelectRadarMerchant}
          />
        );
      case 'timer':
        return (
          <TimerSurface
            timer={timerState}
            onToggleRun={handleToggleTimer}
            onReset={handleResetTimer}
            onAddSeconds={handleAddTimerSeconds}
            onSelectPreset={handleSelectTimerPreset}
          />
        );
      case 'markets':
        return (
          <MarketsSurface
            currency={marketsCurrency}
            onChangeCurrency={handleChangeMarketsCurrency}
            refreshSignal={marketsRefreshSeq}
            onNotifyToast={pushToast}
          />
        );
      case 'notes':
        return (
          <NotesSurface
            notes={notes}
            onAddNote={(text) => void handleAddNote(text)}
            onToggleDone={handleToggleNoteDone}
            onTogglePin={handleToggleNotePin}
            onDeleteNote={handleDeleteNote}
          />
        );
      case 'generated':
        return (
          <EphemeralCardOverlay
            surfaceMode
            card={surface.card}
            tier={surface.tier}
            latencyMs={surface.latencyMs}
            streaming={surface.streaming}
            mutating={mutating}
            onShareCard={handleShareActiveCard}
            onResolvePermission={handleResolvePermission}
            onMutateVoice={handleMutateVoice}
            onDissolve={dissolveToVoid}
            handlers={generatedHandlers}
          />
        );
    }
  };

  const isSurfaceActive = activeSurface.kind !== 'empty';
  const auraKey = getSurfaceAuraKey(activeSurface);

  return (
    <div className="qelya-v6-shell" id="qelya-v6-shell" data-surface={auraKey}>
      {/* 1. Ultra-Minimal Top Header: QelyaMark + Wordmark ONLY (Right completely empty at rest) */}
      <header className="qelya-v6-header" aria-label="En-tête Qelya">
        <div
          className={`qelya-v6-brand${isSurfaceActive ? ' qelya-v6-brand--interactive' : ''}`}
          role={isSurfaceActive ? 'button' : undefined}
          tabIndex={isSurfaceActive ? 0 : undefined}
          onClick={isSurfaceActive ? dissolveToVoid : undefined}
          onKeyDown={
            isSurfaceActive
              ? (e) => {
                  if (e.key === 'Enter' || e.key === ' ') {
                    e.preventDefault();
                    dissolveToVoid();
                  }
                }
              : undefined
          }
          title={isSurfaceActive ? 'Revenir à l’espace calme' : 'Qelya'}
        >
          <span className="qelya-v6-brand-emblem" aria-hidden="true">
            <QelyaMark size={19} />
          </span>
          <span className="qelya-v6-wordmark">Qelya</span>
        </div>

        {/* Right Header: COMPLETELY EMPTY when idle; fades in subtle ← / ✕ ONLY when surface materialized */}
        {isSurfaceActive && (
          <div className="qelya-v6-header-controls">
            {surfaceHistory.length > 0 && (
              <button
                type="button"
                id="btn-surface-back"
                className="qelya-v6-ghost-btn"
                onClick={navigateBackSurface}
                aria-label="Revenir à la vue précédente"
                title="Retour"
              >
                <ArrowLeft size={16} strokeWidth={2} />
              </button>
            )}

            <button
              type="button"
              id="btn-surface-close"
              className="qelya-v6-ghost-btn"
              onClick={dissolveToVoid}
              aria-label="Fermer et revenir à l'espace vide"
              title="Fermer"
            >
              <X size={16} strokeWidth={2} />
            </button>
          </div>
        )}
      </header>

      {/* 2. Center Canvas: Pure Living Orb Void OR Spacious Materialized Surface */}
      <main className="qelya-v6-canvas" id="qelya-v6-canvas">
        {activeSurface.kind === 'empty' ? (
          <QelyaLivingOrb
            listening={voiceListening}
            busy={intentBusy}
            stageLabel={streamStageLabel}
            voiceInterim={voiceInterim}
            onActivateVoice={toggleVoiceListening}
          />
        ) : (
          <section
            key={activeSurface.key}
            id={`qelya-surface-${activeSurface.kind}`}
            className={`qelya-v6-surface-stage${
              activeSurface.kind === 'split' ? ' qelya-v6-surface-stage--split' : ''
            }${dissolving ? ' qelya-v6-surface-stage--dissolving' : ''}`}
            aria-label="Surface active Qelya"
          >
            {(activeSurface.prompt || (intentBusy && streamStageLabel)) && (
              <div className="qelya-v6-prompt-echo-row">
                {intentBusy && streamStageLabel ? (
                  <span className="qelya-v7-stream-pill" id="qelya-stream-stage" role="status">
                    <span className="qelya-v7-live-dot" aria-hidden="true" />
                    {streamStageLabel}
                  </span>
                ) : (
                  activeSurface.prompt && (
                    <span className="qelya-v6-prompt-echo" id="qelya-prompt-echo">
                      « {activeSurface.prompt} »
                    </span>
                  )
                )}
              </div>
            )}

            {activeSurface.kind === 'split' ? (
              <div className="qelya-v7-split-grid" id="qelya-split-comparison">
                <div className="qelya-v7-split-pane">
                  <div className="qelya-v6-surface-scroll-frame">
                    {renderSingleSurface(activeSurface.left)}
                  </div>
                </div>
                <div className="qelya-v7-split-pane">
                  <div className="qelya-v6-surface-scroll-frame">
                    {renderSingleSurface(activeSurface.right)}
                  </div>
                </div>
              </div>
            ) : (
              <div className="qelya-v6-surface-scroll-frame">
                {renderSingleSurface(activeSurface)}
              </div>
            )}
          </section>
        )}
      </main>

      {/* 3. Single Floating Bottom Glass Input Capsule (ZERO Suggestion Chips) */}
      <OmniInputBar
        busy={intentBusy}
        voiceListening={voiceListening}
        voiceInterim={voiceInterim}
        onToggleVoice={toggleVoiceListening}
        onStopVoice={stopVoiceListening}
        onSubmitIntent={(cmd) => void handleRunIntent(cmd)}
        onOpenVision={() => setVisionOpen(true)}
      />

      {/* Floating Subtle Confirmation Toast */}
      {toastMessage && (
        <div role="status" id="os-toast" className="qelya-v6-toast">
          {toastMessage}
        </div>
      )}

      {/* L'Œil Full-Bleed Vision Viewfinder (Opened strictly from L'Œil camera button) */}
      {visionOpen && (
        <VisionViewfinder
          onSelectScene={handleVisionScan}
          onClose={() => setVisionOpen(false)}
        />
      )}

      {/* Single-Use Virtual Card Modal (Opened strictly from Bank / Comparator action) */}
      {virtualCardModal && (
        <VirtualCardModal
          card={virtualCardModal}
          onClose={() => setVirtualCardModal(null)}
        />
      )}

      {/* Quick Pay P2P / QR / NFC Sheet (Opened strictly from Bank surface) */}
      {quickPayOpen && (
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
    </div>
  );
};

export default App;
