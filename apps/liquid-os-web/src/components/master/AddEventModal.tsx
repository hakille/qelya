import React, { useEffect, useState } from 'react';
import { createPortal } from 'react-dom';
import { CalendarPlus, Clock, MapPin, Plus, X } from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';

export interface AddEventPayload {
  title: string;
  time_label: string;
  location: string;
}

export interface AddEventModalProps {
  open: boolean;
  onClose: () => void;
  onAddEvent: (payload: AddEventPayload) => Promise<void> | void;
}

const PRESET_TIMES = ['14:30', '16:00', '18:30', '20:00'] as const;

export const AddEventModal: React.FC<AddEventModalProps> = ({ open, onClose, onAddEvent }) => {
  const [title, setTitle] = useState('');
  const [timeLabel, setTimeLabel] = useState<string>('16:00');
  const [location, setLocation] = useState('');
  const [submitting, setSubmitting] = useState(false);

  useEffect(() => {
    if (!open) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  const canSubmit = title.trim().length > 0 && timeLabel.trim().length > 0 && !submitting;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!canSubmit) return;
    setSubmitting(true);
    tactileFeedback.playSuccessPop();
    try {
      await onAddEvent({
        title: title.trim(),
        time_label: timeLabel.trim(),
        location: location.trim() || 'Paris • Marais',
      });
      setTitle('');
      setLocation('');
      setTimeLabel('16:00');
      onClose();
    } finally {
      setSubmitting(false);
    }
  };

  const portalTarget =
    (typeof document !== 'undefined' &&
      (document.getElementById('liquid-os-chassis') ?? document.body)) ||
    null;

  const modalNode = (
    <div
      className="sheet-backdrop"
      id="timeline-add-event-modal"
      role="dialog"
      aria-modal="true"
      aria-label="Ajouter un moment à ma journée"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <form className="liquid-sheet" onSubmit={handleSubmit}>
        <div className="sheet-drag-handle" aria-hidden="true" />

        <div className="sheet-header">
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <span
              style={{
                width: 32,
                height: 32,
                borderRadius: 10,
                background: 'var(--accent-action-soft)',
                border: '1px solid var(--accent-action-border)',
                color: 'var(--accent-action)',
                display: 'inline-flex',
                alignItems: 'center',
                justifyContent: 'center',
              }}
            >
              <CalendarPlus size={16} />
            </span>
            <div>
              <div className="sheet-title">Nouveau moment</div>
              <div className="sheet-subtitle">Marge de trajet calculée automatiquement</div>
            </div>
          </div>

          <button
            type="button"
            id="btn-close-add-event"
            className="sheet-close-btn"
            aria-label="Fermer"
            onClick={onClose}
          >
            <X size={15} />
          </button>
        </div>

        <div className="sheet-body" style={{ gap: 14 }}>
          <div className="sheet-field">
            <label htmlFor="input-event-title" className="sheet-label">
              Titre
            </label>
            <input
              id="input-event-title"
              type="text"
              autoFocus
              className="sheet-input"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="ex. Café avec Sofia"
              maxLength={64}
            />
          </div>

          <div className="sheet-field">
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              <label
                htmlFor="input-event-time"
                className="sheet-label"
                style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}
              >
                <Clock size={12} />
                Horaire
              </label>
              <input
                id="input-event-time"
                type="time"
                value={timeLabel}
                onChange={(e) => setTimeLabel(e.target.value)}
                className="tabular-nums"
                style={{
                  height: 28,
                  padding: '0 9px',
                  borderRadius: 8,
                  background: 'var(--bg-canvas)',
                  border: '1px solid var(--border-crisp)',
                  color: 'var(--text-primary)',
                  fontSize: 12,
                  fontWeight: 600,
                  colorScheme: 'dark',
                }}
              />
            </div>

            <div
              style={{
                display: 'grid',
                gridTemplateColumns: 'repeat(4, minmax(0, 1fr))',
                gap: 7,
              }}
            >
              {PRESET_TIMES.map((preset) => {
                const active = timeLabel === preset;
                return (
                  <button
                    key={preset}
                    type="button"
                    id={`btn-event-time-${preset.replace(':', '')}`}
                    className="tabular-nums"
                    onClick={() => {
                      tactileFeedback.playTap('light');
                      setTimeLabel(preset);
                    }}
                    style={{
                      height: 36,
                      borderRadius: 11,
                      fontSize: 13,
                      fontWeight: 600,
                      background: active ? 'var(--accent-action-soft)' : 'var(--bg-surface-subtle)',
                      border: `1px solid ${active ? 'var(--accent-action)' : 'var(--border-crisp)'}`,
                      color: active ? 'var(--accent-action)' : 'var(--text-primary)',
                      transition: 'all 140ms ease',
                    }}
                  >
                    {preset}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="sheet-field">
            <label
              htmlFor="input-event-location"
              className="sheet-label"
              style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}
            >
              <MapPin size={12} />
              Lieu
            </label>
            <input
              id="input-event-location"
              type="text"
              className="sheet-input"
              value={location}
              onChange={(e) => setLocation(e.target.value)}
              placeholder="ex. Café Kitsuné, Palais-Royal"
              maxLength={72}
            />
          </div>
        </div>

        <div className="sheet-footer">
          <button
            type="submit"
            id="btn-submit-add-event"
            className="sheet-primary-btn"
            disabled={!canSubmit}
          >
            <Plus size={16} />
            {submitting ? 'Ajout en cours…' : 'Ajouter à ma journée'}
          </button>
        </div>
      </form>
    </div>
  );

  return portalTarget ? createPortal(modalNode, portalTarget) : modalNode;
};
