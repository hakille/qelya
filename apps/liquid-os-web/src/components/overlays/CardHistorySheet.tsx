import React, { useMemo, useState } from 'react';
import {
  Bookmark,
  Check,
  History,
  Pin,
  Share2,
  Sparkles,
  Trash2,
  X,
} from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';
import { normalizeTone, type CardSchema } from '../../lib/types';
import type { StoredCardEntry } from '../../lib/persistence';

export interface CardHistorySheetProps {
  open: boolean;
  recentCards: StoredCardEntry[];
  pinnedCards: StoredCardEntry[];
  onClose: () => void;
  onOpenCard: (entry: StoredCardEntry) => void;
  onTogglePin: (card: CardSchema, tier: string, latencyMs: number) => void;
  onShareEntry: (card: CardSchema) => Promise<void>;
  onRemovePinned: (cardId: number) => void;
}

export const CardHistorySheet: React.FC<CardHistorySheetProps> = ({
  open,
  recentCards,
  pinnedCards,
  onClose,
  onOpenCard,
  onTogglePin,
  onShareEntry,
  onRemovePinned,
}) => {
  const [tab, setTab] = useState<'pinned' | 'recent'>('pinned');
  const [copiedCardId, setCopiedCardId] = useState<number | null>(null);

  const pinnedIds = useMemo(
    () => new Set(pinnedCards.map((p) => p.card.card_id)),
    [pinnedCards]
  );

  if (!open) return null;

  const list = tab === 'pinned' ? pinnedCards : recentCards;

  const handleShare = async (e: React.MouseEvent, card: CardSchema) => {
    e.stopPropagation();
    tactileFeedback.playSuccessPop();
    await onShareEntry(card);
    setCopiedCardId(card.card_id);
    window.setTimeout(() => {
      setCopiedCardId((prev) => (prev === card.card_id ? null : prev));
    }, 1800);
  };

  return (
    <div
      className="sheet-backdrop"
      id="card-history-sheet-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Historique et cartes épinglées"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="liquid-sheet history-sheet">
        <div className="sheet-grabber" aria-hidden="true" />

        <header className="sheet-header">
          <div>
            <h2 className="sheet-title">Cartes &amp; Favoris</h2>
            <p className="sheet-subtitle">
              Épinglez vos cartes utiles ou copiez un lien de partage instantané.
            </p>
          </div>
          <button
            type="button"
            className="sheet-close-btn"
            onClick={onClose}
            aria-label="Fermer l'historique"
          >
            <X size={16} />
          </button>
        </header>

        {/* Segmented Filter Tabs */}
        <div className="history-tabs" role="tablist">
          <button
            type="button"
            id="tab-history-pinned"
            role="tab"
            aria-selected={tab === 'pinned'}
            className={`history-tab ${tab === 'pinned' ? 'is-active' : ''}`}
            onClick={() => {
              tactileFeedback.playTap('light');
              setTab('pinned');
            }}
          >
            <Bookmark size={13} />
            <span>Épinglées</span>
            <span className="history-tab-count tabular-nums">{pinnedCards.length}</span>
          </button>

          <button
            type="button"
            id="tab-history-recent"
            role="tab"
            aria-selected={tab === 'recent'}
            className={`history-tab ${tab === 'recent' ? 'is-active' : ''}`}
            onClick={() => {
              tactileFeedback.playTap('light');
              setTab('recent');
            }}
          >
            <History size={13} />
            <span>Récentes</span>
            <span className="history-tab-count tabular-nums">{recentCards.length}</span>
          </button>
        </div>

        <div className="sheet-body history-sheet__body">
          {list.length === 0 ? (
            <div className="history-empty">
              <Sparkles size={20} color="#60A5FA" />
              <div className="history-empty__title">
                {tab === 'pinned'
                  ? 'Aucune carte épinglée pour le moment'
                  : 'Aucune carte récente dans cette session'}
              </div>
              <p className="history-empty__sub">
                {tab === 'pinned'
                  ? 'Touchez l’icône Épingler en haut de n’importe quelle carte générée pour la retrouver ici.'
                  : 'Essayez « Météo Paris », « 100 € en USD » ou « Quiz Culture » depuis la barre du bas.'}
              </p>
            </div>
          ) : (
            <div className="history-cards-list">
              {list.map((entry) => {
                const isPinned = pinnedIds.has(entry.card.card_id);
                const tone = normalizeTone(entry.card.tone);
                const isCopied = copiedCardId === entry.card.card_id;

                return (
                  <div
                    key={`${tab}-${entry.id}-${entry.card.card_id}`}
                    className="history-card-row"
                    role="button"
                    tabIndex={0}
                    onClick={() => {
                      tactileFeedback.playTap('light');
                      onOpenCard(entry);
                      onClose();
                    }}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' || e.key === ' ') {
                        e.preventDefault();
                        onOpenCard(entry);
                        onClose();
                      }
                    }}
                  >
                    <div className="history-card-row__main">
                      <span
                        className={`panoramic-recent-dot panoramic-recent-dot--${tone}`}
                        aria-hidden="true"
                      />
                      <div className="history-card-row__text">
                        <div className="history-card-row__title">{entry.card.title}</div>
                        <div className="history-card-row__meta">
                          {entry.card.subtitle || 'Carte interactive'} ·{' '}
                          <span className="tabular-nums">{entry.openedAtLabel}</span>
                        </div>
                      </div>
                    </div>

                    <div className="history-card-row__actions">
                      <button
                        type="button"
                        className={`history-icon-btn ${isPinned ? 'is-pinned' : ''}`}
                        title={isPinned ? 'Retirer des favoris' : 'Épingler'}
                        aria-label={isPinned ? 'Retirer des favoris' : 'Épingler cette carte'}
                        onClick={(e) => {
                          e.stopPropagation();
                          tactileFeedback.playTap('light');
                          onTogglePin(entry.card, entry.tier, entry.latencyMs);
                        }}
                      >
                        <Pin size={13} />
                      </button>

                      <button
                        type="button"
                        className={`history-icon-btn ${isCopied ? 'is-copied' : ''}`}
                        title="Copier le lien de partage"
                        aria-label="Copier le lien de partage"
                        onClick={(e) => void handleShare(e, entry.card)}
                      >
                        {isCopied ? <Check size={13} /> : <Share2 size={13} />}
                      </button>

                      {tab === 'pinned' && (
                        <button
                          type="button"
                          className="history-icon-btn"
                          title="Supprimer"
                          aria-label="Retirer cette carte épinglée"
                          onClick={(e) => {
                            e.stopPropagation();
                            tactileFeedback.playTap('light');
                            onRemovePinned(entry.card.card_id);
                          }}
                        >
                          <Trash2 size={13} />
                        </button>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
