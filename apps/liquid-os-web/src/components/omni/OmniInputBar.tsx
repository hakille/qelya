import React, { useRef, useState } from 'react';
import { ArrowUp, Mic, ScanEye } from 'lucide-react';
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
  voiceListening?: boolean;
  voiceInterim?: string;
  onToggleVoice?: () => void;
  onStopVoice?: () => void;
  busy?: boolean;
  placeholder?: string;
}

export const OmniInputBar: React.FC<OmniInputBarProps> = ({
  onSubmitIntent,
  onOpenVision,
  voiceListening = false,
  voiceInterim = '',
  onToggleVoice,
  onStopVoice,
  busy = false,
  placeholder = 'Dis Qelya…',
}) => {
  const [value, setValue] = useState('');
  const inputRef = useRef<HTMLInputElement | null>(null);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = value.trim();
    if (!trimmed || busy) return;
    if (voiceListening && onStopVoice) {
      onStopVoice();
    }
    tactileFeedback.playTap('light');
    onSubmitIntent(trimmed);
    setValue('');
  };

  const activePlaceholder = voiceListening
    ? voiceInterim.trim()
      ? `« ${voiceInterim.trim()} »`
      : 'Je vous écoute…'
    : placeholder;

  const hasText = value.trim().length > 0;

  return (
    <footer className="qelya-v6-dock" aria-label="Barre d'intention Qelya">
      <form className="qelya-v6-capsule-form" onSubmit={handleSubmit}>
        <div
          className={`qelya-v6-capsule${voiceListening ? ' qelya-v6-capsule--listening' : ''}${
            busy ? ' qelya-v6-capsule--busy' : ''
          }`}
          onClick={() => inputRef.current?.focus()}
        >
          {/* Left: Subtle L'Œil Camera / Scan Button */}
          <button
            type="button"
            id="btn-open-vision-eye"
            className="qelya-v6-eye-btn"
            disabled={busy}
            onClick={(e) => {
              e.stopPropagation();
              tactileFeedback.playTap('light');
              if (voiceListening && onStopVoice) onStopVoice();
              onOpenVision();
            }}
            aria-label="Ouvrir L'Œil — Scanner avec la caméra"
            title="L'Œil — Scanner une addition, un menu ou un produit"
          >
            <ScanEye size={19} strokeWidth={1.85} />
          </button>

          {/* Center: Clean Non-Truncating Input ("Dis Qelya…") */}
          <input
            ref={inputRef}
            id="omni-intent-input"
            type="text"
            className="qelya-v6-input"
            placeholder={activePlaceholder}
            autoComplete="off"
            value={value}
            onChange={(e) => setValue(e.target.value)}
            aria-label="Parlez ou écrivez votre demande à Qelya"
          />

          {/* Right: Mic (Web Speech API fr-FR) + Send (↑) */}
          <div className="qelya-v6-capsule-actions">
            <button
              type="button"
              id="btn-omni-voice"
              className={`qelya-v6-mic-btn${voiceListening ? ' qelya-v6-mic-btn--listening' : ''}`}
              disabled={busy}
              onClick={(e) => {
                e.stopPropagation();
                tactileFeedback.playTap(voiceListening ? 'light' : 'medium');
                onToggleVoice?.();
              }}
              aria-pressed={voiceListening}
              aria-label={
                voiceListening
                  ? "Arrêter l'écoute vocale"
                  : 'Activer la commande vocale'
              }
              title={voiceListening ? "Arrêter l'écoute vocale" : 'Dicter en français'}
            >
              {voiceListening ? (
                <span className="omni-voice-wave omni-voice-wave--compact" aria-hidden="true">
                  <span />
                  <span />
                  <span />
                </span>
              ) : (
                <Mic size={16} strokeWidth={2} />
              )}
            </button>

            <button
              type="submit"
              id="btn-omni-submit"
              className={`qelya-v6-send-btn${hasText ? ' qelya-v6-send-btn--ready' : ''}`}
              disabled={!hasText || busy}
              aria-label="Envoyer la demande"
              title="Envoyer"
            >
              <ArrowUp size={16} strokeWidth={2.4} />
            </button>
          </div>
        </div>
      </form>
    </footer>
  );
};
