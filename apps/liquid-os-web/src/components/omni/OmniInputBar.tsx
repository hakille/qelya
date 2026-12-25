import React, { useEffect, useRef, useState } from 'react';
import { ArrowUp, Bookmark, History, Mic, ScanEye, Square } from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';
import type { CardSchema } from '../../lib/types';

export interface RecentCardSummary {
  card: CardSchema;
  tier: string;
  latencyMs: number;
  openedAtLabel: string;
}

interface OmniInputBarProps {
  onSubmitIntent: (command: string) => void;
  onOpenVision: () => void;
  onOpenRecentCard?: (entry: RecentCardSummary) => void;
  onOpenHistory?: () => void;
  onOpenRoutines?: () => void;
  recentCards?: RecentCardSummary[];
  pinnedCount?: number;
  showRecentInBar?: boolean;
  busy?: boolean;
  placeholder?: string;
}

interface OmniSpeechRecognition {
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

const QUICK_INTENT_PILLS: Array<{ label: string; command?: string; action?: 'routines' }> = [
  { label: 'Météo', command: 'météo paris' },
  { label: 'Devises & Calcul', command: '100 eur en usd' },
  { label: 'Savoir', command: "c'est quoi les champs-élysées" },
  { label: 'Quiz', command: 'quiz culture' },
  { label: 'Crédit 250k', command: 'crédit 250000 sur 20 ans à 3.5%' },
  { label: 'Partager 48 €', command: 'split 48 3' },
  { label: 'Routines', action: 'routines' },
  { label: 'Ma journée', command: 'ma journée' },
];

const ANIMATED_PLACEHOLDERS = [
  'Dis Qelya…',
  'Dis Qelya… météo Paris',
  'Dis Qelya… 100 € en USD',
  'Dis Qelya… quiz sciences',
  'Dis Qelya… partager 48 €',
];

function stripWakeWord(raw: string): string {
  return raw
    .trim()
    .replace(/^(?:dis|hey|ok|salut)?\s*(?:qelya|liquid(?:\s+cards)?)[\s,.:;-]*/i, '')
    .trim();
}

export const OmniInputBar: React.FC<OmniInputBarProps> = ({
  onSubmitIntent,
  onOpenVision,
  onOpenRecentCard,
  onOpenHistory,
  onOpenRoutines,
  recentCards = [],
  pinnedCount = 0,
  showRecentInBar = false,
  busy = false,
  placeholder,
}) => {
  const [value, setValue] = useState('');
  const [eyeHovered, setEyeHovered] = useState(false);
  const [voiceListening, setVoiceListening] = useState(false);
  const [voiceInterim, setVoiceInterim] = useState('');
  const [speechSupported, setSpeechSupported] = useState(true);
  const [placeholderIdx, setPlaceholderIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const recognitionRef = useRef<OmniSpeechRecognition | null>(null);

  useEffect(() => {
    if (placeholder) return;
    const timer = window.setInterval(() => {
      setPlaceholderIdx((prev) => (prev + 1) % ANIMATED_PLACEHOLDERS.length);
    }, 3600);
    return () => window.clearInterval(timer);
  }, [placeholder]);

  const stopVoice = () => {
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
  };

  useEffect(() => {
    return () => {
      if (recognitionRef.current) {
        try {
          recognitionRef.current.stop();
        } catch {
          // Ignore unmount cleanup errors
        }
        recognitionRef.current = null;
      }
    };
  }, []);

  const toggleVoiceListening = () => {
    if (busy) return;
    if (voiceListening) {
      tactileFeedback.playTap('light');
      stopVoice();
      return;
    }

    tactileFeedback.playTap('medium');
    setVoiceInterim('');
    setVoiceListening(true);

    const w = window as unknown as {
      SpeechRecognition?: new () => OmniSpeechRecognition;
      webkitSpeechRecognition?: new () => OmniSpeechRecognition;
    };
    const SR = w.SpeechRecognition || w.webkitSpeechRecognition;

    if (!SR) {
      setSpeechSupported(false);
      return;
    }

    setSpeechSupported(true);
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
          onSubmitIntent(cleanedFinal);
        }
      };

      rec.onerror = () => {
        setVoiceListening(false);
        recognitionRef.current = null;
      };

      rec.onend = () => {
        setVoiceListening(false);
        recognitionRef.current = null;
      };

      recognitionRef.current = rec;
      rec.start();
    } catch {
      setSpeechSupported(false);
    }
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = value.trim();
    if (!trimmed || busy) return;
    if (voiceListening) stopVoice();
    onSubmitIntent(trimmed);
    setValue('');
  };

  const activePlaceholder = voiceListening
    ? 'Écoute vocale active…'
    : (placeholder ?? ANIMATED_PLACEHOLDERS[placeholderIdx]);

  return (
    <footer className="omni-dock" aria-label="Barre de commande rapide">
      {/* Hands-Free Voice Wake-Word Live Waveform Strip */}
      {voiceListening && (
        <div
          className="omni-voice-banner"
          id="omni-voice-wake-banner"
          role="status"
          aria-live="polite"
        >
          <div className="omni-voice-banner__left">
            <span className="omni-voice-wave" aria-hidden="true">
              <span />
              <span />
              <span />
              <span />
            </span>
            <span className="omni-voice-banner__text">
              {voiceInterim
                ? `« ${voiceInterim} »`
                : speechSupported
                  ? 'Mains-libres actif · Dites « Dis Qelya… »'
                  : 'Mode vocal prêt · Choisissez une commande vocale'}
            </span>
          </div>
          <button
            type="button"
            className="omni-voice-stop-btn"
            onClick={() => {
              tactileFeedback.playTap('light');
              stopVoice();
            }}
            aria-label="Arrêter l'écoute vocale"
          >
            <Square size={10} fill="currentColor" />
            <span>Stop</span>
          </button>
        </div>
      )}

      <div className="omni-suggestions" role="list" aria-label="Actions rapides">
        {onOpenHistory && (
          <button
            type="button"
            id="omni-pill-history"
            className={`omni-pill ${pinnedCount > 0 ? 'omni-pill--pinned' : 'omni-pill--recent'}`}
            disabled={busy}
            onClick={() => {
              tactileFeedback.playTap('light');
              onOpenHistory();
            }}
          >
            <Bookmark size={11} aria-hidden="true" />
            <span>Favoris{pinnedCount > 0 ? ` (${pinnedCount})` : ''}</span>
          </button>
        )}

        {showRecentInBar &&
          onOpenRecentCard &&
          recentCards.slice(0, 1).map((entry) => (
            <button
              key={`recent-${entry.card.card_id}`}
              type="button"
              className="omni-pill omni-pill--recent"
              disabled={busy}
              onClick={() => {
                tactileFeedback.playTap('light');
                onOpenRecentCard(entry);
              }}
            >
              <History size={11} aria-hidden="true" />
              <span>{entry.card.title}</span>
            </button>
          ))}

        {QUICK_INTENT_PILLS.map((pill, idx) => (
          <button
            key={pill.label}
            type="button"
            id={`omni-suggestion-${idx}`}
            className="omni-pill"
            disabled={busy}
            onClick={() => {
              if (voiceListening) stopVoice();
              if (pill.action === 'routines' && onOpenRoutines) {
                tactileFeedback.playTap('light');
                onOpenRoutines();
              } else if (pill.command) {
                onSubmitIntent(pill.command);
              }
            }}
          >
            {pill.label}
          </button>
        ))}
      </div>

      <form className="omni-bar-row" onSubmit={handleSubmit}>
        <div
          className={`omni-input-wrap${voiceListening ? ' omni-input-wrap--listening' : ''}`}
          onClick={() => inputRef.current?.focus()}
        >
          <input
            ref={inputRef}
            id="omni-intent-input"
            type="text"
            className="omni-input"
            placeholder={activePlaceholder}
            autoComplete="off"
            value={value}
            onChange={(e) => setValue(e.target.value)}
            aria-label="Demander une action en quelques mots"
          />

          <button
            type="button"
            id="btn-omni-voice"
            className={`omni-voice-btn${voiceListening ? ' omni-voice-btn--listening' : ''}`}
            disabled={busy}
            onClick={(e) => {
              e.stopPropagation();
              toggleVoiceListening();
            }}
            aria-pressed={voiceListening}
            aria-label={
              voiceListening
                ? 'Arrêter la commande vocale mains-libres'
                : 'Activer la commande vocale mains-libres'
            }
            title="Voix mains-libres (« Dis Qelya… »)"
          >
            {voiceListening ? (
              <span className="omni-voice-wave omni-voice-wave--compact" aria-hidden="true">
                <span />
                <span />
                <span />
              </span>
            ) : (
              <Mic size={15} />
            )}
          </button>

          <button
            type="submit"
            id="btn-omni-submit"
            className="omni-send-btn"
            disabled={!value.trim() || busy}
            aria-label="Envoyer la demande"
          >
            <ArrowUp size={16} strokeWidth={2.4} />
          </button>
        </div>

        <button
          type="button"
          id="btn-open-vision-eye"
          className="eye-sensor-btn"
          onClick={onOpenVision}
          onMouseEnter={() => setEyeHovered(true)}
          onMouseLeave={() => setEyeHovered(false)}
          aria-label="Ouvrir L'Œil — Scanner avec la caméra"
          title="L'Œil — Viser une addition, un menu ou un produit"
          style={{
            boxShadow: eyeHovered
              ? '0 0 0 4px rgba(59, 130, 246, 0.2), 0 8px 20px rgba(59, 130, 246, 0.38)'
              : '0 4px 14px rgba(2, 6, 18, 0.45)',
          }}
        >
          <ScanEye size={21} />
        </button>
      </form>
    </footer>
  );
};
