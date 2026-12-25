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
  apiAddProject,
  apiBootstrap,
  apiControlSubscription,
  apiCreateP2pChallenge,
  apiCreateSingleUseCard,
  apiExecutePayment,
  apiLedgerTransfer,
  apiMutateCard,
  apiResolvePermission,
  apiRunIntent,
  apiRunVision,
  apiShareCard,
  apiSpendingAnalytics,
  apiTimelineAction,
  apiToggleProject,
  liquidWs,
} from './lib/api';
import { fallbackBootstrap } from './lib/offlineFallback';
import { tactileFeedback } from './lib/haptics';
import {
  loadPersistedState,
  savePersistedPatch,
  type PersistedVaultOverrides,
} from './lib/persistence';
import {
  normalizeTone,
  type CardSchema,
  type MasterDeckState,
  type NewProjectPayload,
  type PaymentReceipt,
  type PermissionDecisionValue,
  type RadarMerchant,
  type RecentTransaction,
  type SingleUseVirtualCard,
  type SpendingAnalyticsResponse,
  type TimelineAddEventPayload,
  type VaultPayData,
  type VisionSceneId,
} from './lib/types';

// ============================================================================
// Active Materialized Surface State Model (v0.6.0 Zero-Chrome Intent Canvas)
// ============================================================================

type DomainSurfaceKind = 'bank' | 'timeline' | 'projects' | 'nearby';

type ActiveSurface =
  | { kind: 'empty' }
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
// Natural French & English Intent Router (Pure Intent-First Surface Materializer)
// ============================================================================

type IntentRoute =
  | { type: 'dissolve' }
  | { type: 'domain'; surface: DomainSurfaceKind }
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

  // 2. Explicit Live Generative Guards (Weather, Calculator/FX, Wikipedia, Quiz)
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

  // 3. Explicit transactional actions go to the gateway (P2P pay, split, compare, subscription freeze/stop, parameterized booking)
  if (
    /^(payer|envoyer|virement|split|partager\s+\d|comparer)\b/.test(norm) ||
    /\b(abo|abonnement)\b.*\b(stop|gel|geler|freeze|plafond|annul|resili)\b/.test(norm) ||
    /\b(resto|restaurant)\b.*\d/.test(norm)
  ) {
    return { type: 'gateway', query: trimmed };
  }

  // 4. Domain Surface — Banque & Carte Titane (VaultPayCard)
  if (
    /\b(mon compte en banque|voir mon compte en banque|ma banque|banque|mon compte|compte bancaire|solde|mon solde|reste a vivre|argent|mon argent|budget|mon budget|ma carte|carte bancaire|carte titane|cb|abonnements?|mes abonnements|abo|depenses?|mes depenses|bank|my bank|my account|balance|spending|subscriptions?|my card|vault)\b/.test(
      norm
    )
  ) {
    return { type: 'domain', surface: 'bank' };
  }

  // 5. Domain Surface — Temps & Agenda (LivingTimelineCard)
  if (
    /\b(mon agenda|agenda|calendrier|mon calendrier|planning|mon planning|rendez[- ]vous|rdv|focus|mon temps|emploi du temps|my schedule|schedule|calendar|my calendar|appointments?)\b/.test(
      norm
    )
  ) {
    return { type: 'domain', surface: 'timeline' };
  }

  // 6. Domain Surface — Projets (ExecutionDeckCard)
  if (
    /\b(mes projets|projets?|mes taches|taches?|todo|to[- ]do|objectifs?|mes objectifs|my projects|projects?|my tasks|tasks?|goals?)\b/.test(
      norm
    )
  ) {
    return { type: 'domain', surface: 'projects' };
  }

  // 7. Domain Surface — Autour de moi (SpatialRadarCard)
  if (
    /\b(autour de moi|autour|lieux|cafes?|restaurants?|resto|la carte|carte|a proximite|proximite|proche|nearby|around me|places|map)\b/.test(
      norm
    )
  ) {
    return { type: 'domain', surface: 'nearby' };
  }

  // 8. Everything else routes to the live intent gateway (with offline fallback)
  return { type: 'gateway', query: trimmed };
}

function getSurfaceAuraKey(surface: ActiveSurface): string {
  if (surface.kind === 'generated') {
    const tone = normalizeTone(surface.card.tone);
    return `generated-${tone}`;
  }
  return surface.kind;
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
// Qelya v0.6.0 Zero-Chrome Pure Intent Shell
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
  const [mutating, setMutating] = useState(false);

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

  // Silently hydrate live data on mount so summoned surfaces appear instantaneously
  useEffect(() => {
    let mounted = true;
    liquidWs.connect();

    const hydrate = async () => {
      const boot = await apiBootstrap();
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

  // Surface Navigation Helpers (Push, Back, Smooth Dissolve to Empty Void)
  const materializeSurface = useCallback((nextSurface: ActiveSurface) => {
    setDissolving(false);
    setActiveSurface((prev) => {
      if (prev.kind !== 'empty' && nextSurface.kind !== 'empty') {
        const isSameDomain = prev.kind !== 'generated' && prev.kind === nextSurface.kind;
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
      // Graceful fallback on browsers without Web Speech API: focus input gently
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

  // Unified Intent Execution Engine (Structured Chip Commands + Natural French/English Routing)
  const handleRunIntent = useCallback(
    async (command: string) => {
      const trimmed = stripWakeWord(command);
      if (!trimmed) return;
      const lower = trimmed.toLowerCase();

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

      // 6. In-place voice-mutation chips when a generated surface is open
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

      // 7. Pure Intent-First Classification (Dissolve / Domain Surface / Live Gateway Surface)
      const route = classifyIntent(trimmed);

      if (route.type === 'dissolve') {
        dissolveToVoid();
        return;
      }

      if (route.type === 'domain') {
        tactileFeedback.playTap('light');
        materializeSurface({
          kind: route.surface,
          prompt: trimmed,
          key: ++surfaceSeqRef.current,
        });
        return;
      }

      setIntentBusy(true);
      try {
        const activeCardId =
          activeSurface.kind === 'generated' ? activeSurface.card.card_id : undefined;
        const res = await apiRunIntent(route.query, activeCardId);
        const directive = res.data.surface_directive;
        if (directive === 'clear') {
          dissolveToVoid();
          return;
        }
        if (
          directive === 'bank' ||
          directive === 'timeline' ||
          directive === 'projects' ||
          directive === 'nearby'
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
      }
    },
    [
      activeSurface,
      dissolveToVoid,
      handleControlSubscription,
      handleCreateVirtualCard,
      handleMutateVoice,
      handleShareActiveCard,
      handleTimelineAction,
      materializeSurface,
      pushToast,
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

  const isSurfaceActive = activeSurface.kind !== 'empty';
  const auraKey = getSurfaceAuraKey(activeSurface);

  return (
    <div
      className="qelya-v6-shell"
      id="qelya-v6-shell"
      data-surface={auraKey}
    >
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
            voiceInterim={voiceInterim}
            onActivateVoice={toggleVoiceListening}
          />
        ) : (
          <section
            key={activeSurface.key}
            id={`qelya-surface-${activeSurface.kind}`}
            className={`qelya-v6-surface-stage${
              dissolving ? ' qelya-v6-surface-stage--dissolving' : ''
            }`}
            aria-label="Surface active Qelya"
          >
            {activeSurface.prompt && (
              <div className="qelya-v6-prompt-echo-row">
                <span className="qelya-v6-prompt-echo" id="qelya-prompt-echo">
                  « {activeSurface.prompt} »
                </span>
              </div>
            )}

            <div className="qelya-v6-surface-scroll-frame">
              {activeSurface.kind === 'bank' && (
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
              )}

              {activeSurface.kind === 'timeline' && (
                <LivingTimelineCard
                  data={masterDeck.living_timeline}
                  onTimelineAction={handleTimelineAction}
                  onTriggerIntent={(cmd) => void handleRunIntent(cmd)}
                />
              )}

              {activeSurface.kind === 'projects' && (
                <ExecutionDeckCard
                  data={masterDeck.execution_deck}
                  onToggleProject={handleToggleProject}
                  onAddProject={handleAddProject}
                  onTriggerIntent={(cmd) => void handleRunIntent(cmd)}
                />
              )}

              {activeSurface.kind === 'nearby' && (
                <SpatialRadarCard
                  data={masterDeck.spatial_radar}
                  onTriggerIntent={(cmd) => void handleRunIntent(cmd)}
                  onSelectMerchant={handleSelectRadarMerchant}
                />
              )}

              {activeSurface.kind === 'generated' && (
                <EphemeralCardOverlay
                  surfaceMode
                  card={activeSurface.card}
                  tier={activeSurface.tier}
                  latencyMs={activeSurface.latencyMs}
                  streaming={activeSurface.streaming}
                  mutating={mutating}
                  onShareCard={handleShareActiveCard}
                  onResolvePermission={handleResolvePermission}
                  onMutateVoice={handleMutateVoice}
                  onDissolve={dissolveToVoid}
                  handlers={generatedHandlers}
                />
              )}
            </div>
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
