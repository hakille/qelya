import React, { useId } from 'react';
import { Pause, Play, Plus, RotateCcw, Timer as TimerIcon } from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';
import type { TimerUiState } from '../../lib/types';

export interface TimerPreset {
  id: string;
  label: string;
  seconds: number;
  title: string;
  isStopwatch?: boolean;
}

export const TIMER_PRESETS: TimerPreset[] = [
  { id: '1m', label: '1 min', seconds: 60, title: 'Minuteur 1 min' },
  { id: '5m', label: '5 min', seconds: 300, title: 'Minuteur 5 min' },
  { id: '15m', label: '15 min', seconds: 900, title: 'Minuteur 15 min' },
  { id: 'pomodoro', label: 'Pomodoro 25m', seconds: 1500, title: 'Pomodoro · Focus' },
  { id: 'chrono', label: 'Chrono', seconds: 0, title: 'Chronomètre', isStopwatch: true },
];

export function formatTimerClock(totalSec: number): string {
  const safe = Math.max(0, Math.floor(totalSec));
  const h = Math.floor(safe / 3600);
  const m = Math.floor((safe % 3600) / 60);
  const s = safe % 60;
  const pad = (n: number) => String(n).padStart(2, '0');
  if (h > 0) return `${pad(h)}:${pad(m)}:${pad(s)}`;
  return `${pad(m)}:${pad(s)}`;
}

/**
 * Plays a gentle crystal bell chord via Web Audio API when a timer completes.
 * Wrapped defensively so browsers with blocked autoplay never raise console errors.
 */
export function playTimerCrystalChime(): void {
  try {
    const AudioCtor =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtor) return;
    const ctx = new AudioCtor();
    const now = ctx.currentTime;
    const freqs = [1046.5, 1318.51, 1567.98]; // C6 - E6 - G6 crystal triad

    freqs.forEach((freq, idx) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(freq, now + idx * 0.12);

      gain.gain.setValueAtTime(0.0001, now + idx * 0.12);
      gain.gain.exponentialRampToValueAtTime(0.085, now + idx * 0.12 + 0.03);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + idx * 0.12 + 1.15);

      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now + idx * 0.12);
      osc.stop(now + idx * 0.12 + 1.2);
    });

    window.setTimeout(() => {
      void ctx.close().catch(() => {});
    }, 1800);
  } catch {
    // AudioContext unavailable or blocked by autoplay policy
  }
}

interface TimerSurfaceProps {
  timer: TimerUiState;
  onToggleRun: () => void;
  onReset: () => void;
  onAddSeconds: (deltaSeconds: number) => void;
  onSelectPreset: (preset: TimerPreset) => void;
}

export const TimerSurface: React.FC<TimerSurfaceProps> = ({
  timer,
  onToggleRun,
  onReset,
  onAddSeconds,
  onSelectPreset,
}) => {
  const uid = useId().replace(/:/g, '');
  const radius = 102;
  const circumference = 2 * Math.PI * radius;

  const displaySeconds = timer.isStopwatch ? timer.elapsedSeconds : timer.remainingSeconds;
  const progressRatio = timer.isStopwatch
    ? (timer.elapsedSeconds % 60) / 60
    : timer.totalSeconds > 0
      ? Math.max(0, Math.min(1, timer.remainingSeconds / timer.totalSeconds))
      : 0;

  const strokeOffset = timer.isStopwatch
    ? circumference * (1 - Math.max(0.06, progressRatio))
    : circumference * (1 - progressRatio);

  const isFinalStretch = !timer.isStopwatch && timer.remainingSeconds > 0 && timer.remainingSeconds <= 30;

  const statusText = timer.completed
    ? 'Terminé'
    : timer.isRunning
      ? timer.isStopwatch
        ? 'Chrono en cours'
        : 'En cours'
      : timer.isStopwatch && timer.elapsedSeconds > 0
        ? 'En pause'
        : !timer.isStopwatch && timer.remainingSeconds < timer.totalSeconds
          ? 'En pause'
          : 'Prêt';

  const statusTone = timer.completed
    ? 'finance'
    : isFinalStretch
      ? 'alert'
      : timer.isRunning
        ? 'action'
        : 'neutral';

  const gradientId = isFinalStretch
    ? `timer-ring-warn-${uid}`
    : timer.isStopwatch
      ? `timer-ring-chrono-${uid}`
      : `timer-ring-ok-${uid}`;

  return (
    <article
      className={`master-card qelya-v7-surface-card qelya-v7-timer-card${
        timer.completed ? ' qelya-v7-timer-card--completed' : ''
      }`}
      id="surface-timer-card"
      aria-label={timer.label}
    >
      <div className="master-card-scroll qelya-v7-timer-scroll">
        <header className="qelya-v7-surface-head">
          <div className="qelya-v7-surface-title-group">
            <span className="qelya-v7-surface-icon qelya-v7-surface-icon--timer" aria-hidden="true">
              <TimerIcon size={17} strokeWidth={2} />
            </span>
            <div>
              <h2 className="qelya-v7-surface-title">{timer.label}</h2>
              <p className="qelya-v7-surface-sub">
                {timer.isStopwatch
                  ? 'Mesure précise seconde par seconde'
                  : `Durée configurée · ${formatTimerClock(timer.totalSeconds)}`}
              </p>
            </div>
          </div>

          <span className={`badge badge--${statusTone} qelya-v7-status-pill`} id="timer-status-badge">
            {timer.isRunning && <span className="qelya-v7-live-dot" aria-hidden="true" />}
            {statusText}
          </span>
        </header>

        {/* VisionOS Glowing Radial Ring */}
        <div className="qelya-v7-timer-ring-stage">
          <svg
            className="qelya-v7-timer-svg"
            viewBox="0 0 240 240"
            fill="none"
            aria-hidden="true"
          >
            <defs>
              <linearGradient id={`timer-ring-ok-${uid}`} x1="0%" y1="0%" x2="100%" y2="100%">
                <stop offset="0%" stopColor="#34D399" />
                <stop offset="52%" stopColor="#38BDF8" />
                <stop offset="100%" stopColor="#3B82F6" />
              </linearGradient>
              <linearGradient id={`timer-ring-warn-${uid}`} x1="0%" y1="0%" x2="100%" y2="100%">
                <stop offset="0%" stopColor="#FBBF24" />
                <stop offset="100%" stopColor="#FB7185" />
              </linearGradient>
              <linearGradient id={`timer-ring-chrono-${uid}`} x1="0%" y1="0%" x2="100%" y2="100%">
                <stop offset="0%" stopColor="#38BDF8" />
                <stop offset="100%" stopColor="#818CF8" />
              </linearGradient>
              <filter id={`timer-glow-${uid}`} x="-20%" y="-20%" width="140%" height="140%">
                <feGaussianBlur stdDeviation="4.5" result="blur" />
                <feMerge>
                  <feMergeNode in="blur" />
                  <feMergeNode in="SourceGraphic" />
                </feMerge>
              </filter>
            </defs>

            {/* Subtle tick marks around outer perimeter */}
            <circle
              cx="120"
              cy="120"
              r="112"
              stroke="rgba(148, 163, 184, 0.14)"
              strokeWidth="1"
              strokeDasharray="2 9.7"
            />

            {/* Background track */}
            <circle
              cx="120"
              cy="120"
              r={radius}
              stroke="rgba(148, 163, 184, 0.12)"
              strokeWidth="8.5"
            />

            {/* Glowing animated progress arc */}
            <circle
              cx="120"
              cy="120"
              r={radius}
              stroke={`url(#${gradientId})`}
              strokeWidth="8.5"
              strokeLinecap="round"
              strokeDasharray={circumference}
              strokeDashoffset={strokeOffset}
              transform="rotate(-90 120 120)"
              filter={`url(#timer-glow-${uid})`}
              className="qelya-v7-timer-arc"
            />
          </svg>

          <div className="qelya-v7-timer-readout">
            <div
              className={`qelya-v7-timer-digits tabular-nums${
                isFinalStretch ? ' qelya-v7-timer-digits--warn' : ''
              }${timer.completed ? ' qelya-v7-timer-digits--done' : ''}`}
              id="timer-readout-clock"
              aria-live="off"
            >
              {formatTimerClock(displaySeconds)}
            </div>
            <div className="qelya-v7-timer-caption">
              {timer.completed
                ? 'Temps écoulé · Signal cristallin'
                : timer.isStopwatch
                  ? 'Temps écoulé'
                  : `sur ${formatTimerClock(timer.totalSeconds)}`}
            </div>
          </div>
        </div>

        {/* Presets Row */}
        <div className="qelya-v7-timer-presets" role="group" aria-label="Préréglages du minuteur">
          {TIMER_PRESETS.map((preset) => {
            const isSelected = preset.isStopwatch
              ? timer.isStopwatch
              : !timer.isStopwatch && timer.totalSeconds === preset.seconds;
            return (
              <button
                key={preset.id}
                type="button"
                id={`btn-timer-preset-${preset.id}`}
                className={`qelya-v7-preset-pill${isSelected ? ' qelya-v7-preset-pill--active' : ''}`}
                onClick={() => {
                  tactileFeedback.playTap('light');
                  onSelectPreset(preset);
                }}
              >
                {preset.label}
              </button>
            );
          })}
        </div>

        {/* Primary Tactile Controls */}
        <div className="qelya-v7-timer-controls">
          <button
            type="button"
            id="btn-timer-reset"
            className="qelya-v7-timer-secondary-btn"
            onClick={() => {
              tactileFeedback.playTap('light');
              onReset();
            }}
            aria-label="Réinitialiser le minuteur"
            title="Réinitialiser"
          >
            <RotateCcw size={16} strokeWidth={2} />
            <span>Réinitialiser</span>
          </button>

          <button
            type="button"
            id="btn-timer-toggle"
            className={`qelya-v7-timer-primary-btn${
              timer.isRunning ? ' qelya-v7-timer-primary-btn--running' : ''
            }`}
            onClick={() => {
              tactileFeedback.playTap('medium');
              onToggleRun();
            }}
            aria-label={timer.isRunning ? 'Mettre en pause' : 'Démarrer le minuteur'}
          >
            {timer.isRunning ? (
              <>
                <Pause size={17} strokeWidth={2.4} />
                <span>Pause</span>
              </>
            ) : (
              <>
                <Play size={17} strokeWidth={2.4} />
                <span>
                  {timer.completed
                    ? 'Relancer'
                    : (!timer.isStopwatch && timer.remainingSeconds < timer.totalSeconds) ||
                        (timer.isStopwatch && timer.elapsedSeconds > 0)
                      ? 'Reprendre'
                      : 'Démarrer'}
                </span>
              </>
            )}
          </button>

          <button
            type="button"
            id="btn-timer-plus-1m"
            className="qelya-v7-timer-secondary-btn"
            disabled={timer.isStopwatch}
            onClick={() => {
              tactileFeedback.playTap('light');
              onAddSeconds(60);
            }}
            aria-label="Ajouter une minute"
            title="Ajouter 1 minute"
          >
            <Plus size={15} strokeWidth={2.2} />
            <span>1 min</span>
          </button>
        </div>
      </div>
    </article>
  );
};
