import React, { useMemo } from 'react';
import {
  ArrowRight,
  Bookmark,
  Calculator,
  CloudSun,
  Command,
  Compass,
  History,
  Pin,
  ScanEye,
  Sliders,
  Sparkles,
} from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';
import { normalizeTone, type ProactiveRoutineDto } from '../../lib/types';
import type { RecentCardSummary } from '../omni/OmniInputBar';

export interface PanoramicAmbientCanvasProps {
  recentCards: RecentCardSummary[];
  pinnedCards?: RecentCardSummary[];
  routines: ProactiveRoutineDto[];
  clockLabel: string;
  locationLabel: string;
  onOpenRecentCard: (entry: RecentCardSummary) => void;
  onRunIntent: (command: string) => void;
  onOpenVision: () => void;
  onOpenRoutines: () => void;
  onOpenCommandPalette?: () => void;
  onOpenHistory?: () => void;
}

interface VisualStarterAction {
  id: string;
  title: string;
  subtitle: string;
  accent: 'blue' | 'emerald' | 'amber' | 'sky';
  icon: React.ReactNode;
  action: 'intent' | 'vision';
  command?: string;
}

const VISUAL_STARTER_ACTIONS: VisualStarterAction[] = [
  {
    id: 'starter-weather',
    title: 'Météo en direct',
    subtitle: 'Courbe horaire, pluie & prévisions 5 jours',
    accent: 'blue',
    icon: <CloudSun size={19} />,
    action: 'intent',
    command: 'météo paris',
  },
  {
    id: 'starter-credit',
    title: 'Calcul & Devises FX',
    subtitle: 'EUR / USD / GBP / CHF / JPY / XOF & crédit',
    accent: 'emerald',
    icon: <Calculator size={19} />,
    action: 'intent',
    command: '100 eur en usd',
  },
  {
    id: 'starter-champs',
    title: 'Explorer Les Champs-Élysées',
    subtitle: 'Fiche éditoriale illustrée & faits vérifiés',
    accent: 'amber',
    icon: <Compass size={19} />,
    action: 'intent',
    command: "c'est quoi les champs-élysées",
  },
  {
    id: 'starter-eye',
    title: 'Scanner avec L’Œil',
    subtitle: 'Addition, menu étranger, affiche ou produit',
    accent: 'sky',
    icon: <ScanEye size={19} />,
    action: 'vision',
  },
];

const QUICK_EMPTY_CHIPS: Array<{ label: string; command: string }> = [
  { label: 'Ma journée', command: 'ma journée' },
  { label: 'Quiz Culture', command: 'quiz culture' },
  { label: 'Crédit 250k', command: 'crédit 250000 sur 20 ans à 3.5%' },
  { label: 'Split 48 3', command: 'split 48 3' },
];

export const PanoramicAmbientCanvas: React.FC<PanoramicAmbientCanvasProps> = ({
  recentCards,
  pinnedCards = [],
  routines,
  clockLabel,
  locationLabel,
  onOpenRecentCard,
  onRunIntent,
  onOpenVision,
  onOpenRoutines,
  onOpenCommandPalette,
  onOpenHistory,
}) => {
  const activeRoutines = useMemo(
    () => routines.filter((r) => r.enabled),
    [routines]
  );

  return (
    <div className="panoramic-canvas" id="panoramic-ambient-canvas">
      {/* Top Spatial Header */}
      <header className="panoramic-canvas__header">
        <div className="panoramic-canvas__title-block">
          <div className="panoramic-canvas__eyebrow">
            <span className="panoramic-canvas__live-dot" aria-hidden="true" />
            <span>Espace Vivant</span>
          </div>
          <h2 className="panoramic-canvas__title">Votre surface contextuelle</h2>
          <p className="panoramic-canvas__subtitle">
            Chaque demande matérialise sa carte ici, côte à côte avec vos cartes principales.
          </p>
        </div>

        <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'flex-end', gap: 6 }}>
          <div className="panoramic-canvas__meta-pill tabular-nums">
            <span>{locationLabel}</span>
            <span aria-hidden="true">·</span>
            <span>{clockLabel}</span>
          </div>
          {onOpenCommandPalette && (
            <button
              type="button"
              className="panoramic-cmdk-btn"
              onClick={() => {
                tactileFeedback.playTap('light');
                onOpenCommandPalette();
              }}
            >
              <Command size={11} />
              <span>Palette rapide</span>
              <kbd>⌘K</kbd>
            </button>
          )}
        </div>
      </header>

      {/* Scrollable Center Body */}
      <div className="panoramic-canvas__body">
        {/* 0. Cartes Épinglées (Favorites) */}
        {pinnedCards.length > 0 && (
          <section className="panoramic-section" aria-label="Cartes épinglées">
            <div className="panoramic-section__head">
              <span className="panoramic-section__label">
                <Bookmark size={12} aria-hidden="true" />
                <span>Cartes épinglées</span>
              </span>
              {onOpenHistory && (
                <button
                  type="button"
                  className="panoramic-link-btn"
                  onClick={onOpenHistory}
                >
                  Gérer ({pinnedCards.length})
                </button>
              )}
            </div>
            <div className="panoramic-recent-chips" role="list">
              {pinnedCards.slice(0, 6).map((entry) => (
                <button
                  key={`panoramic-pin-${entry.card.card_id}`}
                  type="button"
                  role="listitem"
                  className="panoramic-recent-chip panoramic-recent-chip--pinned"
                  onClick={() => {
                    tactileFeedback.playTap('light');
                    onOpenRecentCard(entry);
                  }}
                >
                  <Pin size={11} color="#FBBF24" aria-hidden="true" />
                  <span className="panoramic-recent-title">{entry.card.title}</span>
                </button>
              ))}
            </div>
          </section>
        )}

        {/* 1. Cartes Récentes */}
        <section className="panoramic-section" aria-label="Cartes récentes">
          <div className="panoramic-section__head">
            <span className="panoramic-section__label">
              <History size={12} aria-hidden="true" />
              <span>Cartes récentes</span>
            </span>
            <span className="panoramic-section__count tabular-nums">
              {recentCards.length > 0 ? `${recentCards.length} en session` : 'Session prête'}
            </span>
          </div>

          {recentCards.length > 0 ? (
            <div className="panoramic-recent-chips" role="list">
              {recentCards.map((entry) => {
                const tone = normalizeTone(entry.card.tone);
                return (
                  <button
                    key={`panoramic-recent-${entry.card.card_id}`}
                    type="button"
                    role="listitem"
                    className="panoramic-recent-chip"
                    onClick={() => {
                      tactileFeedback.playTap('light');
                      onOpenRecentCard(entry);
                    }}
                  >
                    <span
                      className={`panoramic-recent-dot panoramic-recent-dot--${tone}`}
                      aria-hidden="true"
                    />
                    <span className="panoramic-recent-title">{entry.card.title}</span>
                    <span className="panoramic-recent-time tabular-nums">
                      {entry.openedAtLabel}
                    </span>
                  </button>
                );
              })}
            </div>
          ) : (
            <div className="panoramic-recent-empty">
              <span className="panoramic-recent-empty__hint">
                Vos dernières cartes générées apparaîtront ici pour y revenir en un clic.
              </span>
              <div className="panoramic-empty-starters">
                {QUICK_EMPTY_CHIPS.map((chip) => (
                  <button
                    key={chip.label}
                    type="button"
                    className="panoramic-mini-chip"
                    onClick={() => {
                      tactileFeedback.playTap('light');
                      onRunIntent(chip.command);
                    }}
                  >
                    <Sparkles size={10} aria-hidden="true" />
                    <span>{chip.label}</span>
                  </button>
                ))}
              </div>
            </div>
          )}
        </section>

        {/* 2. Actions Rapides Visuelles */}
        <section className="panoramic-section" aria-label="Actions rapides visuelles">
          <div className="panoramic-section__head">
            <span className="panoramic-section__label">
              <Sparkles size={12} aria-hidden="true" />
              <span>Actions rapides visuelles</span>
            </span>
            <span className="panoramic-section__count">1 geste</span>
          </div>

          <div className="panoramic-starters-grid">
            {VISUAL_STARTER_ACTIONS.map((item) => (
              <button
                key={item.id}
                type="button"
                id={`btn-panoramic-${item.id}`}
                className={`panoramic-starter-card panoramic-starter-card--${item.accent}`}
                onClick={() => {
                  tactileFeedback.playTap('medium');
                  if (item.action === 'vision') {
                    onOpenVision();
                  } else if (item.command) {
                    onRunIntent(item.command);
                  }
                }}
              >
                <div className="panoramic-starter-card__top">
                  <span
                    className={`panoramic-starter-icon panoramic-starter-icon--${item.accent}`}
                    aria-hidden="true"
                  >
                    {item.icon}
                  </span>
                  <ArrowRight size={14} className="panoramic-starter-arrow" aria-hidden="true" />
                </div>
                <div className="panoramic-starter-title">{item.title}</div>
                <div className="panoramic-starter-sub">{item.subtitle}</div>
              </button>
            ))}
          </div>
        </section>
      </div>

      {/* 3. Routines Proactives actives */}
      <footer className="panoramic-routines-bar" id="panoramic-routines-status">
        <div className="panoramic-routines-bar__left">
          <div className="panoramic-routines-bar__headline">
            <span className="panoramic-routines-dot" aria-hidden="true" />
            <span className="panoramic-routines-title tabular-nums">
              {activeRoutines.length}{' '}
              {activeRoutines.length > 1
                ? 'routines proactives actives'
                : 'routine proactive active'}
            </span>
          </div>
          <div className="panoramic-routines-tags">
            {activeRoutines.length > 0 ? (
              activeRoutines.slice(0, 3).map((r) => (
                <span key={r.routine_id} className="panoramic-routine-pill">
                  {r.title}
                </span>
              ))
            ) : (
              <span className="panoramic-routine-pill panoramic-routine-pill--muted">
                Activez vos automatisations en un clic
              </span>
            )}
          </div>
        </div>

        <button
          type="button"
          id="btn-panoramic-open-routines"
          className="panoramic-routines-cta"
          onClick={() => {
            tactileFeedback.playTap('light');
            onOpenRoutines();
          }}
        >
          <Sliders size={13} />
          <span>Autonomie &amp; Routines</span>
          <ArrowRight size={13} />
        </button>
      </footer>
    </div>
  );
};

export default PanoramicAmbientCanvas;
