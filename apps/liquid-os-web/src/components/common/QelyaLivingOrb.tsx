import React, { useId } from 'react';
import { tactileFeedback } from '../../lib/haptics';

interface QelyaLivingOrbProps {
  listening?: boolean;
  busy?: boolean;
  stageLabel?: string | null;
  voiceInterim?: string;
  onActivateVoice: () => void;
}

/**
 * Qelya v0.7.0 — Living Presence Orb.
 * Pure procedural SVG + CSS iridescent liquid glass presence:
 * - Soft breathing atmospheric aura (Sapphire -> Liquid Cyan -> Trust Emerald)
 * - Counter-rotating caustic light filaments
 * - Frosted obsidian-sapphire glass sphere with specular refraction
 * - Reactive pulse ripples while listening or streaming SSE synthesis stages
 * - Clickable to start/stop French voice dictation directly
 */
export const QelyaLivingOrb: React.FC<QelyaLivingOrbProps> = ({
  listening = false,
  busy = false,
  stageLabel = null,
  voiceInterim = '',
  onActivateVoice,
}) => {
  const uid = useId().replace(/:/g, '');
  const stateClass = listening
    ? 'qelya-orb--listening'
    : busy
      ? 'qelya-orb--busy'
      : 'qelya-orb--idle';

  const whisperText = listening
    ? voiceInterim.trim()
      ? `« ${voiceInterim.trim()} »`
      : 'Je vous écoute…'
    : busy
      ? stageLabel?.trim() || 'Analyse de votre intention…'
      : 'Parlez ou écrivez pour afficher ce dont vous avez besoin';

  const handlePress = () => {
    tactileFeedback.playTap(listening ? 'light' : 'medium');
    onActivateVoice();
  };

  return (
    <div className="qelya-v6-void" id="qelya-empty-void">
      <div className={`qelya-orb-stage ${stateClass}`}>
        {/* Ambient multi-layered atmospheric nebula */}
        <div className="qelya-orb-aura qelya-orb-aura--outer" aria-hidden="true" />
        <div className="qelya-orb-aura qelya-orb-aura--inner" aria-hidden="true" />

        {/* Reactive concentric sonar waves when listening or materializing */}
        {(listening || busy) && (
          <div className="qelya-orb-ripples" aria-hidden="true">
            <span className="qelya-orb-ripple qelya-orb-ripple--1" />
            <span className="qelya-orb-ripple qelya-orb-ripple--2" />
            <span className="qelya-orb-ripple qelya-orb-ripple--3" />
          </div>
        )}

        <button
          type="button"
          id="qelya-living-orb"
          className="qelya-orb-button"
          onClick={handlePress}
          aria-pressed={listening}
          aria-label={
            listening
              ? "Arrêter l'écoute vocale Qelya"
              : 'Parler à Qelya — Activer la commande vocale'
          }
          title={listening ? 'Arrêter la dictée vocale' : 'Toucher pour parler à Qelya'}
        >
          <svg
            className="qelya-orb-svg"
            viewBox="0 0 240 240"
            fill="none"
            xmlns="http://www.w3.org/2000/svg"
            aria-hidden="true"
          >
            <defs>
              {/* Core deep liquid obsidian-sapphire depth */}
              <radialGradient id={`orb-depth-${uid}`} cx="38%" cy="32%" r="72%">
                <stop offset="0%" stopColor="#1E3A6E" stopOpacity="0.95" />
                <stop offset="42%" stopColor="#0E1D3D" stopOpacity="0.96" />
                <stop offset="78%" stopColor="#081124" stopOpacity="0.98" />
                <stop offset="100%" stopColor="#050A16" stopOpacity="1" />
              </radialGradient>

              {/* Liquid cyan caustic bloom */}
              <radialGradient id={`orb-cyan-${uid}`} cx="34%" cy="30%" r="58%">
                <stop offset="0%" stopColor="#7DD3FC" stopOpacity="0.88" />
                <stop offset="44%" stopColor="#38BDF8" stopOpacity="0.46" />
                <stop offset="100%" stopColor="#2563EB" stopOpacity="0" />
              </radialGradient>

              {/* Trust emerald internal refraction */}
              <radialGradient id={`orb-emerald-${uid}`} cx="70%" cy="72%" r="54%">
                <stop offset="0%" stopColor="#34D399" stopOpacity="0.72" />
                <stop offset="48%" stopColor="#10B981" stopOpacity="0.34" />
                <stop offset="100%" stopColor="#065F46" stopOpacity="0" />
              </radialGradient>

              {/* Electric sapphire inner sheen */}
              <radialGradient id={`orb-sapphire-${uid}`} cx="58%" cy="28%" r="52%">
                <stop offset="0%" stopColor="#60A5FA" stopOpacity="0.58" />
                <stop offset="56%" stopColor="#3B82F6" stopOpacity="0.2" />
                <stop offset="100%" stopColor="#1D4ED8" stopOpacity="0" />
              </radialGradient>

              {/* Specular top-left glass crescent */}
              <linearGradient id={`orb-spec-${uid}`} x1="64" y1="48" x2="156" y2="128" gradientUnits="userSpaceOnUse">
                <stop offset="0%" stopColor="#F8FAFC" stopOpacity="0.72" />
                <stop offset="45%" stopColor="#BAE6FD" stopOpacity="0.22" />
                <stop offset="100%" stopColor="#F8FAFC" stopOpacity="0" />
              </linearGradient>

              {/* Perimeter iridescent glass rim */}
              <linearGradient id={`orb-rim-${uid}`} x1="48" y1="48" x2="192" y2="192" gradientUnits="userSpaceOnUse">
                <stop offset="0%" stopColor="#BAE6FD" stopOpacity="0.75" />
                <stop offset="38%" stopColor="#3B82F6" stopOpacity="0.48" />
                <stop offset="72%" stopColor="#10B981" stopOpacity="0.52" />
                <stop offset="100%" stopColor="#E0F2FE" stopOpacity="0.4" />
              </linearGradient>

              {/* Orbiting caustic filament gradients */}
              <linearGradient id={`orb-fil-a-${uid}`} x1="20" y1="60" x2="220" y2="180" gradientUnits="userSpaceOnUse">
                <stop offset="0%" stopColor="#38BDF8" stopOpacity="0" />
                <stop offset="32%" stopColor="#7DD3FC" stopOpacity="0.78" />
                <stop offset="68%" stopColor="#3B82F6" stopOpacity="0.55" />
                <stop offset="100%" stopColor="#10B981" stopOpacity="0" />
              </linearGradient>

              <linearGradient id={`orb-fil-b-${uid}`} x1="210" y1="48" x2="34" y2="196" gradientUnits="userSpaceOnUse">
                <stop offset="0%" stopColor="#10B981" stopOpacity="0" />
                <stop offset="38%" stopColor="#34D399" stopOpacity="0.68" />
                <stop offset="72%" stopColor="#38BDF8" stopOpacity="0.45" />
                <stop offset="100%" stopColor="#2563EB" stopOpacity="0" />
              </linearGradient>

              <linearGradient id={`orb-fil-c-${uid}`} x1="40" y1="120" x2="200" y2="120" gradientUnits="userSpaceOnUse">
                <stop offset="0%" stopColor="#60A5FA" stopOpacity="0" />
                <stop offset="50%" stopColor="#E0F2FE" stopOpacity="0.55" />
                <stop offset="100%" stopColor="#34D399" stopOpacity="0" />
              </linearGradient>

              <filter id={`orb-blur-soft-${uid}`} x="-25%" y="-25%" width="150%" height="150%">
                <feGaussianBlur stdDeviation="8" />
              </filter>

              <filter id={`orb-glow-${uid}`} x="-30%" y="-30%" width="160%" height="160%">
                <feGaussianBlur stdDeviation="3.5" result="blur" />
                <feMerge>
                  <feMergeNode in="blur" />
                  <feMergeNode in="SourceGraphic" />
                </feMerge>
              </filter>

              <clipPath id={`orb-clip-${uid}`}>
                <circle cx="120" cy="120" r="64" />
              </clipPath>
            </defs>

            {/* Orbiting outer caustic light filaments */}
            <g className="qelya-orb-orbit qelya-orb-orbit--a" filter={`url(#orb-glow-${uid})`}>
              <ellipse
                cx="120"
                cy="120"
                rx="96"
                ry="42"
                transform="rotate(-24 120 120)"
                stroke={`url(#orb-fil-a-${uid})`}
                strokeWidth="1.4"
                strokeLinecap="round"
                strokeDasharray="150 95 65 110"
              />
            </g>

            <g className="qelya-orb-orbit qelya-orb-orbit--b" filter={`url(#orb-glow-${uid})`}>
              <ellipse
                cx="120"
                cy="120"
                rx="90"
                ry="38"
                transform="rotate(34 120 120)"
                stroke={`url(#orb-fil-b-${uid})`}
                strokeWidth="1.25"
                strokeLinecap="round"
                strokeDasharray="115 105 55 125"
              />
            </g>

            <g className="qelya-orb-orbit qelya-orb-orbit--c">
              <ellipse
                cx="120"
                cy="120"
                rx="82"
                ry="54"
                transform="rotate(-68 120 120)"
                stroke={`url(#orb-fil-c-${uid})`}
                strokeWidth="0.9"
                strokeOpacity="0.6"
                strokeDasharray="90 140"
              />
            </g>

            {/* Primary Iridescent Liquid Glass Core */}
            <g className="qelya-orb-core">
              {/* Base deep glass sphere */}
              <circle cx="120" cy="120" r="64" fill={`url(#orb-depth-${uid})`} />

              {/* Internal drifting caustic light plumes clipped to sphere */}
              <g clipPath={`url(#orb-clip-${uid})`}>
                <g className="qelya-orb-caustic qelya-orb-caustic--1" filter={`url(#orb-blur-soft-${uid})`}>
                  <ellipse cx="98" cy="96" rx="44" ry="34" fill={`url(#orb-cyan-${uid})`} />
                </g>
                <g className="qelya-orb-caustic qelya-orb-caustic--2" filter={`url(#orb-blur-soft-${uid})`}>
                  <ellipse cx="146" cy="146" rx="42" ry="34" fill={`url(#orb-emerald-${uid})`} />
                </g>
                <g className="qelya-orb-caustic qelya-orb-caustic--3" filter={`url(#orb-blur-soft-${uid})`}>
                  <ellipse cx="142" cy="92" rx="34" ry="28" fill={`url(#orb-sapphire-${uid})`} />
                </g>

                {/* Internal liquid horizon wave filament */}
                <path
                  className="qelya-orb-horizon"
                  d="M52 126C78 108 106 138 134 118C154 104 172 114 190 122"
                  stroke={`url(#orb-fil-a-${uid})`}
                  strokeWidth="2.2"
                  strokeLinecap="round"
                  opacity="0.72"
                  filter={`url(#orb-glow-${uid})`}
                />
                <path
                  className="qelya-orb-horizon qelya-orb-horizon--alt"
                  d="M54 138C84 150 112 114 146 132C166 142 178 134 190 128"
                  stroke={`url(#orb-fil-b-${uid})`}
                  strokeWidth="1.6"
                  strokeLinecap="round"
                  opacity="0.58"
                />

                {/* Top-left specular glass dome highlight */}
                <path
                  d="M74 92C83 70 105 58 130 61C142 62.5 151 67 157 73C144 69 128 69 112 75C94 82 82 94 75 107C72 102 72 97 74 92Z"
                  fill={`url(#orb-spec-${uid})`}
                />

                {/* Soft luminous core pearl */}
                <circle
                  cx="120"
                  cy="120"
                  r={listening ? 14 : 10}
                  fill="#E0F2FE"
                  fillOpacity={listening ? 0.42 : 0.24}
                  filter={`url(#orb-blur-soft-${uid})`}
                />
              </g>

              {/* Crisp iridescent glass perimeter rim */}
              <circle
                cx="120"
                cy="120"
                r="63.5"
                stroke={`url(#orb-rim-${uid})`}
                strokeWidth="1.25"
              />

              {/* Subtle inner specular reflection arc */}
              <path
                d="M78 152C92 170 116 179 140 174"
                stroke="#34D399"
                strokeOpacity="0.44"
                strokeWidth="1.2"
                strokeLinecap="round"
              />
            </g>
          </svg>
        </button>
      </div>

      {/* Single restrained French whisper line */}
      <p
        className={`qelya-v6-whisper ${listening || busy ? 'qelya-v6-whisper--active' : ''}`}
        id="qelya-empty-whisper"
        role="status"
        aria-live="polite"
      >
        {whisperText}
      </p>
    </div>
  );
};
