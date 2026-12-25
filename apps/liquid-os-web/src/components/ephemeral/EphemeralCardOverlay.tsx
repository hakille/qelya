import React, { useMemo, useRef, useState } from 'react';
import { Check, Mic, Pin, Share2, Sparkles, X } from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';
import { normalizeTone, type CardSchema } from '../../lib/types';
import { PrimitiveRenderer, type PrimitiveActionHandlers } from '../primitives/PrimitiveRenderer';

interface EphemeralCardOverlayProps {
  card: CardSchema;
  tier: string;
  latencyMs: number;
  streaming?: boolean;
  mutating?: boolean;
  embedded?: boolean;
  surfaceMode?: boolean;
  isPinned?: boolean;
  handlers: PrimitiveActionHandlers;
  onResolvePermission?: PrimitiveActionHandlers['onResolvePermission'];
  onTogglePin?: (card: CardSchema, tier: string, latencyMs: number) => void;
  onShareCard?: () => Promise<{ share_id: string; share_url: string } | null>;
  onMutateVoice: (voiceCommand: string) => Promise<void>;
  onDissolve: () => void;
}

interface BrowserSpeechRecognition {
  lang: string;
  interimResults: boolean;
  maxAlternatives: number;
  onresult: ((event: { results: ArrayLike<ArrayLike<{ transcript: string }>> }) => void) | null;
  onerror: (() => void) | null;
  onend: (() => void) | null;
  start: () => void;
  stop: () => void;
}

function consumerOriginLabel(tier: string, streaming: boolean): string {
  if (streaming) return 'Analyse en cours…';
  const lower = tier.toLowerCase();
  if (lower.includes('œil') || lower.includes('oeil') || lower.includes('vision') || lower.includes('tier 2')) {
    return 'Analysé par L’Œil';
  }
  if (lower.includes('tier 1') || lower.includes('wasm') || lower.includes('lsm')) {
    return 'Suggestions en direct';
  }
  if (lower.includes('tier 0') || lower.includes('local') || lower.includes('reflex')) {
    return 'Instantané';
  }
  return 'En direct';
}

function sanitizeSubtitle(subtitle?: string | null): string | null {
  if (!subtitle) return null;
  const lower = subtitle.toLowerCase();
  if (lower.includes('lcbp') || lower.includes('tier ') || lower.includes('wasm') || lower.includes('ed25519')) {
    return 'Votre carte se prépare…';
  }
  return subtitle;
}

function getContextualAdjustmentPills(card: CardSchema): string[] {
  const hasSplit = card.nodes.some((n) => 'SplitAllocator' in n);
  const hasMenu = card.nodes.some((n) => 'FilteredList' in n);
  const hasSub = card.nodes.some((n) => 'SubscriptionGuard' in n);
  const hasPay = card.nodes.some((n) => 'VerifiedPayTrigger' in n);
  const hasTime = card.nodes.some((n) => 'TimeSlotPicker' in n || 'TimelineStream' in n);

  const textContext = `${card.title} ${card.subtitle ?? ''}`.toLowerCase();
  const isFoodContext =
    hasMenu ||
    (!hasSplit &&
      /(déjeuner|dejeuner|resto|restaurant|menu|repas|dîner|diner|cuisine|plat|manger|ramen|sushi|brunch)/i.test(
        textContext
      ));

  if (isFoodContext) {
    return hasMenu
      ? ['Sans gluten', 'Plafonne à 20 €', 'Ajoute 1 personne']
      : ['Sans gluten', 'Plafonne à 20 €', 'Plutôt demain matin'];
  }
  if (hasSplit) {
    return ['Ajoute 1 personne', 'Plafonne à 20 €', 'Plutôt demain matin'];
  }
  if (hasPay) {
    return ['Plafonne à 20 €', 'Ajoute 1 personne', 'Plutôt demain matin'];
  }
  if (hasSub) {
    return ['Plafonne à 20 €', 'Plutôt demain matin', 'Ajoute 1 personne'];
  }
  if (hasTime) {
    return ['Plutôt demain matin', 'Plafonne à 20 €', 'Ajoute 1 personne'];
  }
  return ['Plafonne à 20 €', 'Ajoute 1 personne', 'Plutôt demain matin'];
}

function shouldShowMutationBar(card: CardSchema, streaming: boolean): boolean {
  if (streaming) return false;
  const isSelfContainedInteractive = card.nodes.some(
    (n) =>
      'WeatherWidget' in n ||
      'KnowledgeCard' in n ||
      'CalculatorCard' in n ||
      'QuizCard' in n ||
      'ProgressSkeleton' in n
  );
  if (isSelfContainedInteractive) return false;
  return card.nodes.some(
    (n) =>
      'SplitAllocator' in n ||
      'FilteredList' in n ||
      'SubscriptionGuard' in n ||
      'VerifiedPayTrigger' in n ||
      'TimeSlotPicker' in n ||
      'PriceComparator' in n ||
      'OptionSelector' in n
  );
}

export const EphemeralCardOverlay: React.FC<EphemeralCardOverlayProps> = ({
  card,
  tier,
  latencyMs,
  streaming = false,
  mutating = false,
  embedded = false,
  surfaceMode = false,
  isPinned = false,
  handlers,
  onResolvePermission,
  onTogglePin,
  onShareCard,
  onMutateVoice,
  onDissolve,
}) => {
  const [dragX, setDragX] = useState(0);
  const [dragging, setDragging] = useState(false);
  const [dissolving, setDissolving] = useState(false);
  const [listening, setListening] = useState(false);
  const [voiceTranscript, setVoiceTranscript] = useState<string | null>(null);
  const [shareCopied, setShareCopied] = useState(false);

  const startXRef = useRef<number | null>(null);
  const recognitionRef = useRef<BrowserSpeechRecognition | null>(null);

  const resolvedHandlers = useMemo<PrimitiveActionHandlers>(
    () =>
      onResolvePermission
        ? { ...handlers, onResolvePermission }
        : handlers,
    [handlers, onResolvePermission]
  );

  const adjustmentPills = useMemo(() => getContextualAdjustmentPills(card), [card]);
  const originPill = useMemo(() => consumerOriginLabel(tier, streaming), [tier, streaming]);
  const cleanSubtitle = useMemo(() => sanitizeSubtitle(card.subtitle), [card.subtitle]);
  const showMutationBar = useMemo(
    () => (surfaceMode ? shouldShowMutationBar(card, streaming) : true),
    [card, streaming, surfaceMode]
  );

  const triggerDissolve = () => {
    setDissolving(true);
    window.setTimeout(() => {
      onDissolve();
    }, 210);
  };

  const handleHeaderPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (surfaceMode) return;
    if ((e.target as HTMLElement).closest('button')) return;
    startXRef.current = e.clientX;
    setDragging(true);
  };

  const handleHeaderPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (surfaceMode || startXRef.current === null) return;
    const dx = e.clientX - startXRef.current;
    if (dx < 0) setDragX(dx);
  };

  const handleHeaderPointerUp = () => {
    if (surfaceMode) return;
    if (dragX < -95) {
      triggerDissolve();
    } else {
      setDragX(0);
    }
    startXRef.current = null;
    setDragging(false);
  };

  const handleShareClick = async () => {
    const fn = onShareCard ?? handlers.onShareCard;
    if (!fn) return;
    tactileFeedback.playSuccessPop();
    await fn();
    setShareCopied(true);
    window.setTimeout(() => setShareCopied(false), 1800);
  };

  const startVoiceHold = () => {
    setVoiceTranscript(null);
    setListening(true);
    const w = window as unknown as {
      SpeechRecognition?: new () => BrowserSpeechRecognition;
      webkitSpeechRecognition?: new () => BrowserSpeechRecognition;
    };
    const SR = w.SpeechRecognition || w.webkitSpeechRecognition;
    if (SR) {
      try {
        const rec = new SR();
        rec.lang = 'fr-FR';
        rec.interimResults = false;
        rec.maxAlternatives = 1;
        rec.onresult = (event) => {
          const text = event.results[0]?.[0]?.transcript?.trim();
          if (text) {
            setVoiceTranscript(text);
            void onMutateVoice(text);
          }
        };
        rec.onerror = () => setListening(false);
        rec.onend = () => setListening(false);
        recognitionRef.current = rec;
        rec.start();
      } catch {
        // Fallback when mic unavailable
      }
    }
  };

  const stopVoiceHold = () => {
    if (recognitionRef.current) {
      try {
        recognitionRef.current.stop();
      } catch {
        // Ignore
      }
      recognitionRef.current = null;
    }
    setListening(false);
  };

  const tone = normalizeTone(card.tone);
  const isInline = embedded || surfaceMode;

  return (
    <div
      className={
        surfaceMode
          ? 'qelya-v6-generated-stage'
          : embedded
            ? 'ephemeral-embedded-stage'
            : 'ephemeral-backdrop'
      }
      id="ephemeral-stack-overlay"
      role={isInline ? 'region' : 'dialog'}
      aria-label={card.title}
      onClick={(e) => {
        if (!isInline && e.target === e.currentTarget) triggerDissolve();
      }}
    >
      <article
        id={`ephemeral-card-${card.card_id}`}
        className={`ephemeral-card ${embedded ? 'ephemeral-card--embedded' : ''} ${
          surfaceMode ? 'ephemeral-card--surface' : ''
        } ${dragging ? 'ephemeral-card--dragging' : ''} ${
          dissolving ? 'ephemeral-card--dissolving' : ''
        }`}
        style={
          !surfaceMode && dragX < 0
            ? { transform: `translate3d(${dragX}px, 0, 0)`, opacity: Math.max(0.35, 1 + dragX / 260) }
            : undefined
        }
      >
        {/* Clean Consumer Header */}
        <div
          className="ephemeral-handle-bar"
          onPointerDown={handleHeaderPointerDown}
          onPointerMove={handleHeaderPointerMove}
          onPointerUp={handleHeaderPointerUp}
          onPointerCancel={handleHeaderPointerUp}
        >
          <div className="ephemeral-meta-pills">
            <span className={`badge badge--${tone}`}>
              <Sparkles size={11} />
              {originPill}
            </span>
          </div>

          <div className="ephemeral-header-actions">
            {!surfaceMode && onTogglePin && !streaming && (
              <button
                type="button"
                id="btn-pin-ephemeral"
                className={`ephemeral-action-btn ${isPinned ? 'is-pinned' : ''}`}
                onClick={() => {
                  tactileFeedback.playTap('medium');
                  onTogglePin(card, tier, latencyMs);
                }}
                title={isPinned ? 'Retirer des favoris' : 'Épingler cette carte'}
                aria-label={isPinned ? 'Retirer des favoris' : 'Épingler cette carte'}
                aria-pressed={isPinned}
              >
                <Pin size={12} />
                <span>{isPinned ? 'Épinglée' : 'Épingler'}</span>
              </button>
            )}

            {(onShareCard || handlers.onShareCard) && !streaming && (
              <button
                type="button"
                id="btn-share-ephemeral"
                className={`ephemeral-action-btn ${shareCopied ? 'is-copied' : ''}`}
                onClick={() => void handleShareClick()}
                title="Copier le lien de partage"
                aria-label="Partager cette carte"
              >
                {shareCopied ? <Check size={12} /> : <Share2 size={12} />}
                <span>{shareCopied ? 'Copié' : 'Partager'}</span>
              </button>
            )}

            {!surfaceMode && (
              <button
                type="button"
                id="btn-dissolve-ephemeral"
                className="ephemeral-dissolve-btn"
                onClick={triggerDissolve}
                aria-label="Fermer la carte"
              >
                <span>Fermer</span>
                <X size={13} />
              </button>
            )}
          </div>
        </div>

        <header className="ephemeral-header">
          <h2 className="ephemeral-title" id="ephemeral-card-title">
            {card.title}
          </h2>
          {cleanSubtitle && <p className="ephemeral-subtitle">{cleanSubtitle}</p>}
        </header>

        <div className="ephemeral-body" style={{ paddingBottom: 24 }}>
          {card.nodes.map((node, index) => (
            <PrimitiveRenderer
              key={`${card.card_id}-${card.revision}-${index}`}
              node={node}
              handlers={resolvedHandlers}
            />
          ))}
        </div>

        {/* Sleek Bottom Voice & Direct Adjustment Bar (contextual cards only in surfaceMode) */}
        {showMutationBar && (
          <div className="mutation-bar" aria-label="Ajuster cette carte">
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                fontSize: 10.5,
                color: 'var(--text-muted)',
              }}
            >
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5, fontWeight: 500 }}>
                <Sparkles size={11} color="#3B82F6" />
                Ajuster cette carte
              </span>
              {mutating && <span style={{ color: 'var(--accent-action)', fontWeight: 500 }}>Mise à jour…</span>}
              {streaming && !mutating && (
                <span style={{ color: 'var(--accent-action)', fontWeight: 500 }}>Analyse en cours…</span>
              )}
            </div>

            <div className="mutation-pills">
              {adjustmentPills.map((cmd, idx) => (
                <button
                  key={cmd}
                  type="button"
                  id={`btn-mutate-preset-${idx}`}
                  className="mutation-pill"
                  disabled={mutating}
                  onClick={() => void onMutateVoice(cmd)}
                >
                  {cmd}
                </button>
              ))}
            </div>

            <button
              type="button"
              id="btn-voice-mutate-hold"
              className={`voice-hold-btn ${listening ? 'voice-hold-btn--listening' : ''}`}
              disabled={mutating}
              onPointerDown={startVoiceHold}
              onPointerUp={stopVoiceHold}
              onPointerLeave={stopVoiceHold}
              onPointerCancel={stopVoiceHold}
            >
              {listening ? (
                <span
                  className="voice-waveform-bars"
                  aria-hidden="true"
                  style={{ display: 'inline-flex', alignItems: 'center', gap: 2.5, height: 14 }}
                >
                  {[8, 14, 10, 14, 7].map((h, i) => (
                    <span
                      key={i}
                      style={{
                        width: 2.5,
                        height: h,
                        borderRadius: 999,
                        background: '#3B82F6',
                        display: 'inline-block',
                      }}
                    />
                  ))}
                </span>
              ) : (
                <Mic size={13.5} />
              )}
              <span>
                {listening
                  ? 'Écoute en cours… Relâchez pour appliquer'
                  : voiceTranscript
                  ? `Ajusté : « ${voiceTranscript} »`
                  : 'Ajuster à la voix'}
              </span>
            </button>
          </div>
        )}
      </article>
    </div>
  );
};
