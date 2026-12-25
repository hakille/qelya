import React, { useMemo, useState } from 'react';
import { Check, Pin, Plus, StickyNote, Trash2 } from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';
import type { NoteRecord } from '../../lib/types';

interface NotesSurfaceProps {
  notes: NoteRecord[];
  onAddNote: (text: string) => void;
  onToggleDone: (id: string) => void;
  onTogglePin: (id: string) => void;
  onDeleteNote: (id: string) => void;
}

function formatNoteDate(iso: string): string {
  try {
    const dt = new Date(iso);
    if (Number.isNaN(dt.getTime())) return 'Aujourd’hui';
    const now = new Date();
    const isToday =
      dt.getDate() === now.getDate() &&
      dt.getMonth() === now.getMonth() &&
      dt.getFullYear() === now.getFullYear();
    if (isToday) {
      return `Aujourd’hui · ${dt.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })}`;
    }
    return dt.toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' });
  } catch {
    return 'Aujourd’hui';
  }
}

export const NotesSurface: React.FC<NotesSurfaceProps> = ({
  notes,
  onAddNote,
  onToggleDone,
  onTogglePin,
  onDeleteNote,
}) => {
  const [draft, setDraft] = useState('');

  const { pinnedNotes, activeNotes, doneNotes } = useMemo(() => {
    const pinned: NoteRecord[] = [];
    const active: NoteRecord[] = [];
    const done: NoteRecord[] = [];
    for (const note of notes) {
      if (note.done) {
        done.push(note);
      } else if (note.pinned) {
        pinned.push(note);
      } else {
        active.push(note);
      }
    }
    return { pinnedNotes: pinned, activeNotes: active, doneNotes: done };
  }, [notes]);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const cleaned = draft.trim();
    if (!cleaned) return;
    tactileFeedback.playTap('medium');
    onAddNote(cleaned);
    setDraft('');
  };

  const renderNoteRow = (note: NoteRecord) => (
    <div
      key={note.id}
      id={`note-item-${note.id}`}
      className={`qelya-v7-note-row${note.done ? ' qelya-v7-note-row--done' : ''}${
        note.pinned && !note.done ? ' qelya-v7-note-row--pinned' : ''
      }`}
    >
      <button
        type="button"
        className={`qelya-v7-note-check${note.done ? ' qelya-v7-note-check--checked' : ''}`}
        onClick={() => {
          tactileFeedback.playTap('light');
          onToggleDone(note.id);
        }}
        aria-label={note.done ? 'Marquer comme à faire' : 'Marquer comme terminée'}
        aria-pressed={note.done}
      >
        {note.done && <Check size={12} strokeWidth={3} />}
      </button>

      <div
        className="qelya-v7-note-body"
        role="button"
        tabIndex={0}
        onClick={() => {
          tactileFeedback.playTap('light');
          onToggleDone(note.id);
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            onToggleDone(note.id);
          }
        }}
      >
        <div className="qelya-v7-note-text">{note.text}</div>
        <div className="qelya-v7-note-meta">{formatNoteDate(note.updated_at || note.created_at)}</div>
      </div>

      <div className="qelya-v7-note-actions">
        <button
          type="button"
          className={`qelya-v7-note-icon-btn${note.pinned ? ' qelya-v7-note-icon-btn--pinned' : ''}`}
          onClick={() => {
            tactileFeedback.playTap('light');
            onTogglePin(note.id);
          }}
          aria-label={note.pinned ? 'Désépingler la note' : 'Épingler la note'}
          aria-pressed={note.pinned}
          title={note.pinned ? 'Désépingler' : 'Épingler'}
        >
          <Pin size={13.5} />
        </button>

        <button
          type="button"
          className="qelya-v7-note-icon-btn qelya-v7-note-icon-btn--danger"
          onClick={() => {
            tactileFeedback.playTap('light');
            onDeleteNote(note.id);
          }}
          aria-label="Supprimer la note"
          title="Supprimer"
        >
          <Trash2 size={13.5} />
        </button>
      </div>
    </div>
  );

  const openCount = pinnedNotes.length + activeNotes.length;

  return (
    <article
      className="master-card qelya-v7-surface-card qelya-v7-notes-card"
      id="surface-notes-card"
      aria-label="Mes notes"
    >
      <div className="master-card-scroll qelya-v7-notes-scroll">
        <header className="qelya-v7-surface-head">
          <div className="qelya-v7-surface-title-group">
            <span className="qelya-v7-surface-icon qelya-v7-surface-icon--notes" aria-hidden="true">
              <StickyNote size={17} strokeWidth={2} />
            </span>
            <div>
              <h2 className="qelya-v7-surface-title">Mes notes</h2>
              <p className="qelya-v7-surface-sub">
                Enregistrées automatiquement sur votre espace
              </p>
            </div>
          </div>

          <span className="badge badge--neutral tabular-nums" id="notes-count-badge">
            {openCount} {openCount > 1 ? 'actives' : 'active'}
          </span>
        </header>

        {/* Inline Quick-Add Input */}
        <form className="qelya-v7-note-add-form" onSubmit={handleSubmit}>
          <input
            type="text"
            id="input-new-note"
            className="qelya-v7-note-add-input"
            placeholder="Nouvelle note…"
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            aria-label="Ajouter une nouvelle note"
          />
          <button
            type="submit"
            id="btn-add-note"
            className="qelya-v7-note-add-btn"
            disabled={!draft.trim()}
            aria-label="Enregistrer la note"
            title="Ajouter"
          >
            <Plus size={16} strokeWidth={2.4} />
          </button>
        </form>

        {notes.length === 0 ? (
          <div className="qelya-v7-notes-empty">
            <StickyNote size={26} strokeWidth={1.6} />
            <p>Aucune note pour l’instant</p>
            <span>Dites « note : acheter du café » pour en capturer une instantanément.</span>
          </div>
        ) : (
          <div className="qelya-v7-notes-sections">
            {pinnedNotes.length > 0 && (
              <section className="qelya-v7-notes-group" aria-label="Notes épinglées">
                <div className="qelya-v7-notes-section-label">Épinglées</div>
                <div className="qelya-v7-notes-list">{pinnedNotes.map(renderNoteRow)}</div>
              </section>
            )}

            {activeNotes.length > 0 && (
              <section className="qelya-v7-notes-group" aria-label="Notes en cours">
                {pinnedNotes.length > 0 && (
                  <div className="qelya-v7-notes-section-label">Notes</div>
                )}
                <div className="qelya-v7-notes-list">{activeNotes.map(renderNoteRow)}</div>
              </section>
            )}

            {doneNotes.length > 0 && (
              <section className="qelya-v7-notes-group" aria-label="Notes terminées">
                <div className="qelya-v7-notes-section-label">Terminées ({doneNotes.length})</div>
                <div className="qelya-v7-notes-list">{doneNotes.map(renderNoteRow)}</div>
              </section>
            )}
          </div>
        )}
      </div>
    </article>
  );
};
