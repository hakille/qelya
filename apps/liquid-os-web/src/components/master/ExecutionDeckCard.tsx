import React, { useEffect, useMemo, useState } from 'react';
import {
  ArrowUpRight,
  CalendarClock,
  Check,
  Pause,
  Play,
  Plus,
  RotateCcw,
  Sparkles,
  Timer,
  X,
} from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';
import type { ExecutionDeckData, ProjectMicroAction } from '../../lib/types';

export interface NewProjectPayload {
  title: string;
  category: string;
  next_action: string;
  due_hint?: string;
}

export interface ExecutionDeckCardProps {
  data: ExecutionDeckData;
  onToggleProject: (projectId: string) => void | Promise<void>;
  onAddProject?: (payload: NewProjectPayload) => void | Promise<void>;
  onTriggerIntent?: (command: string) => void;
}

const CREATOR_CATEGORIES = ['Voyage', 'Travail', 'Sport', 'Perso'] as const;
const FOCUS_DURATION_SEC = 15 * 60; // 15-minute Focus Sprint

interface FocusTimerState {
  projectId: string;
  remainingSec: number;
  running: boolean;
  finished: boolean;
}

function formatCountdown(seconds: number): string {
  const clamped = Math.max(0, Math.floor(seconds));
  const mins = Math.floor(clamped / 60);
  const secs = clamped % 60;
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}

function getCategoryStyle(category: string): { bg: string; border: string; color: string } {
  const lower = category.toLowerCase();
  if (lower.includes('voyage') || lower.includes('logistique')) {
    return {
      bg: 'rgba(59, 130, 246, 0.13)',
      border: 'rgba(59, 130, 246, 0.32)',
      color: '#60A5FA',
    };
  }
  if (lower.includes('sport') || lower.includes('santé') || lower.includes('sante')) {
    return {
      bg: 'rgba(16, 185, 129, 0.13)',
      border: 'rgba(16, 185, 129, 0.34)',
      color: '#34D399',
    };
  }
  if (lower.includes('admin') || lower.includes('finance')) {
    return {
      bg: 'rgba(245, 158, 11, 0.13)',
      border: 'rgba(245, 158, 11, 0.34)',
      color: '#FBBF24',
    };
  }
  return {
    bg: 'rgba(148, 163, 184, 0.12)',
    border: 'rgba(148, 163, 184, 0.24)',
    color: '#CBD5E1',
  };
}

function getContextualIntent(project: ProjectMicroAction): { label: string; command: string } | null {
  const haystack = `${project.title} ${project.next_action} ${project.category}`.toLowerCase();
  if (
    haystack.includes('tokyo') ||
    haystack.includes('voyage') ||
    haystack.includes('jr pass') ||
    haystack.includes('hôtel') ||
    haystack.includes('hotel')
  ) {
    return { label: 'Préparer une carte', command: 'budget' };
  }
  if (
    haystack.includes('billet') ||
    haystack.includes('lyon') ||
    haystack.includes('train') ||
    haystack.includes('tgv') ||
    haystack.includes('déplacement')
  ) {
    return { label: 'Préparer une carte', command: 'gare lyon 18h' };
  }
  if (
    haystack.includes('achat') ||
    haystack.includes('acheter') ||
    haystack.includes('casque') ||
    haystack.includes('timbre') ||
    haystack.includes('€')
  ) {
    return { label: 'Préparer une carte', command: 'comparer casque 349' };
  }
  if (
    haystack.includes('reçu') ||
    haystack.includes('note de frais') ||
    haystack.includes('bistro') ||
    haystack.includes('addition')
  ) {
    return { label: 'Préparer une carte', command: 'split 48 3' };
  }
  return null;
}

const RadialProgressRing: React.FC<{ pct: number; completed: boolean }> = ({ pct, completed }) => {
  const clamped = Math.min(100, Math.max(0, Math.round(pct)));
  const size = 46;
  const strokeWidth = 3.5;
  const radius = (size - strokeWidth) / 2;
  const circumference = 2 * Math.PI * radius;
  const offset = circumference - (clamped / 100) * circumference;
  const strokeColor = completed || clamped >= 100 ? '#10B981' : '#3B82F6';

  return (
    <div
      className="project-ring-wrap"
      style={{
        position: 'relative',
        width: size,
        height: size,
        flexShrink: 0,
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
      }}
      aria-label={`${clamped}% accompli`}
    >
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`} style={{ transform: 'rotate(-90deg)' }}>
        <circle
          cx={size / 2}
          cy={size / 2}
          r={radius}
          fill="none"
          stroke="rgba(38, 50, 77, 0.85)"
          strokeWidth={strokeWidth}
        />
        <circle
          cx={size / 2}
          cy={size / 2}
          r={radius}
          fill="none"
          stroke={strokeColor}
          strokeWidth={strokeWidth}
          strokeLinecap="round"
          strokeDasharray={circumference}
          strokeDashoffset={offset}
          style={{
            transition: 'stroke-dashoffset 420ms cubic-bezier(0.22, 1, 0.36, 1), stroke 220ms ease',
          }}
        />
      </svg>
      <span
        className="tabular-nums"
        style={{
          position: 'absolute',
          fontSize: 10.5,
          fontWeight: 700,
          letterSpacing: '-0.02em',
          color: completed ? '#10B981' : '#F8FAFC',
        }}
      >
        {clamped}%
      </span>
    </div>
  );
};

export const ExecutionDeckCard: React.FC<ExecutionDeckCardProps> = ({
  data,
  onToggleProject,
  onAddProject,
  onTriggerIntent,
}) => {
  const [busyId, setBusyId] = useState<string | null>(null);
  const [localAdditions, setLocalAdditions] = useState<ProjectMicroAction[]>([]);
  const [localCompletedOverrides, setLocalCompletedOverrides] = useState<Record<string, boolean>>({});
  const [creatorOpen, setCreatorOpen] = useState(false);
  const [addingProject, setAddingProject] = useState(false);

  // Inline creator fields
  const [newTitle, setNewTitle] = useState('');
  const [newCategory, setNewCategory] = useState<string>('Voyage');
  const [newNextAction, setNewNextAction] = useState('');
  const [newDueHint, setNewDueHint] = useState('');

  // Built-in 15-Minute Focus Sprint Timer
  const [focusTimer, setFocusTimer] = useState<FocusTimerState | null>(null);

  useEffect(() => {
    if (!focusTimer || !focusTimer.running) return;
    const intervalId = window.setInterval(() => {
      setFocusTimer((prev) => {
        if (!prev || !prev.running) return prev;
        if (prev.remainingSec <= 1) {
          tactileFeedback.playSettledChime();
          return { ...prev, remainingSec: 0, running: false, finished: true };
        }
        return { ...prev, remainingSec: prev.remainingSec - 1 };
      });
    }, 1000);
    return () => window.clearInterval(intervalId);
  }, [focusTimer?.running, focusTimer?.projectId]);

  // Merge backend projects with any optimistic local-only additions (deduplicated by title)
  const projects = useMemo(() => {
    const serverTitles = new Set(data.projects.map((p) => p.title.trim().toLowerCase()));
    const pendingLocal = localAdditions.filter((p) => !serverTitles.has(p.title.trim().toLowerCase()));
    return [...pendingLocal, ...data.projects].map((p) => {
      if (p.project_id.startsWith('local-proj-') && p.project_id in localCompletedOverrides) {
        const done = localCompletedOverrides[p.project_id];
        return {
          ...p,
          completed: done,
          progress_pct: done ? 100 : 15,
        };
      }
      return p;
    });
  }, [data.projects, localAdditions, localCompletedOverrides]);

  const doneCount = projects.filter((p) => p.completed).length;
  const totalCount = projects.length;
  const completionPct = totalCount > 0 ? Math.round((doneCount / totalCount) * 100) : 0;

  const handleToggle = async (proj: ProjectMicroAction) => {
    if (proj.project_id.startsWith('local-proj-')) {
      setLocalCompletedOverrides((prev) => ({
        ...prev,
        [proj.project_id]: !proj.completed,
      }));
      if (!proj.completed) {
        tactileFeedback.playSettledChime();
      }
      return;
    }

    setBusyId(proj.project_id);
    try {
      await onToggleProject(proj.project_id);
      if (!proj.completed) {
        tactileFeedback.playSettledChime();
      }
    } finally {
      setBusyId(null);
    }
  };

  const handleCreateProject = async (e: React.FormEvent) => {
    e.preventDefault();
    const title = newTitle.trim();
    const nextAction = newNextAction.trim();
    const dueHint = newDueHint.trim();
    if (!title || !nextAction) return;

    const payload: NewProjectPayload = {
      title,
      category: newCategory,
      next_action: nextAction,
      ...(dueHint ? { due_hint: dueHint } : {}),
    };

    setAddingProject(true);
    try {
      if (onAddProject) {
        await onAddProject(payload);
      } else {
        setLocalAdditions((prev) => [
          {
            project_id: `local-proj-${Date.now()}`,
            title,
            category: newCategory,
            progress_pct: 15,
            next_action: nextAction,
            due_hint: dueHint || 'Cette semaine',
            completed: false,
          },
          ...prev,
        ]);
      }
      setNewTitle('');
      setNewNextAction('');
      setNewDueHint('');
      setNewCategory('Voyage');
      setCreatorOpen(false);
    } finally {
      setAddingProject(false);
    }
  };

  const startFocusSprint = (projectId: string) => {
    setFocusTimer({
      projectId,
      remainingSec: FOCUS_DURATION_SEC,
      running: true,
      finished: false,
    });
  };

  const toggleFocusRunning = () => {
    setFocusTimer((prev) => {
      if (!prev) return null;
      if (prev.finished) {
        return { ...prev, remainingSec: FOCUS_DURATION_SEC, running: true, finished: false };
      }
      return { ...prev, running: !prev.running };
    });
  };

  const resetFocusSprint = () => {
    setFocusTimer((prev) =>
      prev ? { ...prev, remainingSec: FOCUS_DURATION_SEC, running: false, finished: false } : null
    );
  };

  const closeFocusSprint = () => {
    setFocusTimer(null);
  };

  return (
    <article className="master-card" aria-label="Vos Projets" id="master-card-execution">
      <div className="master-card-scroll">
        {/* Clean Consumer Header */}
        <div className="master-card-top" style={{ alignItems: 'center' }}>
          <div>
            <h2 className="master-card-title" style={{ marginTop: 0, fontSize: 20, letterSpacing: '-0.025em' }}>
              Vos Projets
            </h2>
            <div
              className="tabular-nums"
              style={{
                marginTop: 3,
                fontSize: 12.5,
                color: doneCount > 0 ? '#10B981' : '#94A3B8',
                fontWeight: 500,
              }}
            >
              {doneCount} sur {totalCount} terminées aujourd’hui
            </div>
          </div>

          <button
            type="button"
            id="btn-new-project"
            onClick={() => setCreatorOpen((v) => !v)}
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              gap: 5,
              height: 32,
              padding: '0 12px',
              borderRadius: 999,
              background: creatorOpen ? 'rgba(148, 163, 184, 0.14)' : 'rgba(59, 130, 246, 0.16)',
              border: `1px solid ${creatorOpen ? '#26324D' : 'rgba(59, 130, 246, 0.42)'}`,
              color: creatorOpen ? '#F8FAFC' : '#60A5FA',
              fontSize: 12,
              fontWeight: 600,
              cursor: 'pointer',
              flexShrink: 0,
              transition: 'all 140ms ease',
            }}
          >
            {creatorOpen ? <X size={13} /> : <Plus size={13} strokeWidth={2.5} />}
            <span>{creatorOpen ? 'Fermer' : 'Nouveau'}</span>
          </button>
        </div>

        {/* Subtle Daily Momentum Bar */}
        <div
          style={{
            height: 4,
            borderRadius: 999,
            background: '#0A0F1D',
            border: '1px solid rgba(38, 50, 77, 0.6)',
            overflow: 'hidden',
          }}
          aria-hidden="true"
        >
          <div
            style={{
              width: `${Math.max(6, completionPct)}%`,
              height: '100%',
              borderRadius: 999,
              background: doneCount === totalCount && totalCount > 0 ? '#10B981' : '#3B82F6',
              transition: 'width 380ms cubic-bezier(0.22, 1, 0.36, 1), background 200ms ease',
            }}
          />
        </div>

        {/* Sleek Inline Creator Form */}
        {creatorOpen && (
          <form
            id="form-new-project"
            onSubmit={handleCreateProject}
            style={{
              padding: 14,
              borderRadius: 16,
              background: '#101727',
              border: '1px solid #26324D',
              display: 'flex',
              flexDirection: 'column',
              gap: 10,
            }}
          >
            <div style={{ fontSize: 12.5, fontWeight: 600, color: '#F8FAFC' }}>
              Nouveau projet
            </div>

            <input
              type="text"
              id="input-project-title"
              value={newTitle}
              onChange={(e) => setNewTitle(e.target.value)}
              placeholder="Titre (ex. Week-end à Lisbonne)"
              required
              style={{
                width: '100%',
                height: 36,
                padding: '0 12px',
                borderRadius: 10,
                background: '#0A0F1D',
                border: '1px solid #26324D',
                color: '#F8FAFC',
                fontSize: 13,
                outline: 'none',
              }}
            />

            {/* Category Chips */}
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }} role="group" aria-label="Catégorie">
              {CREATOR_CATEGORIES.map((cat) => {
                const active = newCategory === cat;
                return (
                  <button
                    key={cat}
                    type="button"
                    onClick={() => setNewCategory(cat)}
                    style={{
                      height: 27,
                      padding: '0 11px',
                      borderRadius: 999,
                      fontSize: 11.5,
                      fontWeight: 600,
                      cursor: 'pointer',
                      background: active ? 'rgba(59, 130, 246, 0.2)' : '#0A0F1D',
                      border: `1px solid ${active ? '#3B82F6' : '#26324D'}`,
                      color: active ? '#F8FAFC' : '#94A3B8',
                      transition: 'all 140ms ease',
                    }}
                  >
                    {cat}
                  </button>
                );
              })}
            </div>

            <input
              type="text"
              id="input-project-action"
              value={newNextAction}
              onChange={(e) => setNewNextAction(e.target.value)}
              placeholder="Prochaine micro-action concrète…"
              required
              style={{
                width: '100%',
                height: 36,
                padding: '0 12px',
                borderRadius: 10,
                background: '#0A0F1D',
                border: '1px solid #26324D',
                color: '#F8FAFC',
                fontSize: 13,
                outline: 'none',
              }}
            />

            <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
              <input
                type="text"
                id="input-project-due"
                value={newDueHint}
                onChange={(e) => setNewDueHint(e.target.value)}
                placeholder="Échéance (ex. Vendredi)"
                style={{
                  flex: 1,
                  minWidth: 0,
                  height: 34,
                  padding: '0 11px',
                  borderRadius: 10,
                  background: '#0A0F1D',
                  border: '1px solid #26324D',
                  color: '#F8FAFC',
                  fontSize: 12.5,
                  outline: 'none',
                }}
              />
              <button
                type="submit"
                id="btn-submit-project"
                disabled={addingProject || !newTitle.trim() || !newNextAction.trim()}
                style={{
                  height: 34,
                  padding: '0 14px',
                  borderRadius: 10,
                  background: '#3B82F6',
                  color: '#F8FAFC',
                  fontSize: 12,
                  fontWeight: 600,
                  border: 'none',
                  cursor: addingProject ? 'default' : 'pointer',
                  opacity: addingProject || !newTitle.trim() || !newNextAction.trim() ? 0.5 : 1,
                  flexShrink: 0,
                }}
              >
                {addingProject ? 'Ajout…' : 'Ajouter'}
              </button>
            </div>
          </form>
        )}

        {/* Project Cards List */}
        <div style={{ display: 'flex', flexDirection: 'column', gap: 11 }}>
          {projects.map((proj) => {
            const isBusy = busyId === proj.project_id;
            const catStyle = getCategoryStyle(proj.category);
            const isFocusTarget = focusTimer?.projectId === proj.project_id;
            const focusElapsedPct = isFocusTarget
              ? Math.min(100, Math.round(((FOCUS_DURATION_SEC - focusTimer.remainingSec) / FOCUS_DURATION_SEC) * 100))
              : 0;
            const contextualAction = !proj.completed ? getContextualIntent(proj) : null;

            return (
              <div
                key={proj.project_id}
                id={`project-card-${proj.project_id}`}
                className={`project-card project-card-v2 ${proj.completed ? 'project-card--done' : ''}`}
                style={{
                  padding: 14,
                  borderRadius: 16,
                  background: isFocusTarget && focusTimer.running ? '#132035' : '#101727',
                  border: `1px solid ${
                    proj.completed
                      ? 'rgba(16, 185, 129, 0.36)'
                      : isFocusTarget && focusTimer.running
                      ? 'rgba(16, 185, 129, 0.48)'
                      : 'rgba(38, 50, 77, 0.72)'
                  }`,
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 11,
                  transition: 'border-color 180ms ease, background 180ms ease',
                }}
              >
                {/* Header Row: Radial Progress Ring + Title / Category / Due */}
                <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                  <RadialProgressRing pct={proj.progress_pct} completed={proj.completed} />

                  <div style={{ flex: 1, minWidth: 0 }}>
                    <div
                      className="project-title"
                      style={{
                        fontSize: 14.5,
                        fontWeight: 600,
                        color: proj.completed ? '#CBD5E1' : '#F8FAFC',
                        lineHeight: 1.25,
                        whiteSpace: 'nowrap',
                        overflow: 'hidden',
                        textOverflow: 'ellipsis',
                      }}
                    >
                      {proj.title}
                    </div>

                    <div
                      style={{
                        display: 'flex',
                        alignItems: 'center',
                        flexWrap: 'wrap',
                        gap: 6,
                        marginTop: 5,
                      }}
                    >
                      <span
                        style={{
                          display: 'inline-flex',
                          alignItems: 'center',
                          height: 20,
                          padding: '0 8px',
                          borderRadius: 999,
                          background: catStyle.bg,
                          border: `1px solid ${catStyle.border}`,
                          color: catStyle.color,
                          fontSize: 10.5,
                          fontWeight: 600,
                        }}
                      >
                        {proj.category}
                      </span>

                      {proj.due_hint && (
                        <span
                          style={{
                            display: 'inline-flex',
                            alignItems: 'center',
                            gap: 4,
                            fontSize: 11,
                            color: '#94A3B8',
                          }}
                        >
                          <CalendarClock size={11} />
                          {proj.due_hint}
                        </span>
                      )}
                    </div>
                  </div>
                </div>

                {/* ONE Concrete Next Micro-Action with Tactile Circular Checkbox */}
                <button
                  type="button"
                  id={`btn-project-toggle-${proj.project_id}`}
                  className="project-action-btn"
                  disabled={isBusy}
                  onClick={() => void handleToggle(proj)}
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    gap: 11,
                    width: '100%',
                    textAlign: 'left',
                    padding: '10px 12px',
                    borderRadius: 13,
                    background: proj.completed ? 'rgba(16, 185, 129, 0.11)' : '#151D2F',
                    border: `1px solid ${proj.completed ? 'rgba(16, 185, 129, 0.36)' : '#26324D'}`,
                    cursor: isBusy ? 'wait' : 'pointer',
                    transition: 'all 180ms cubic-bezier(0.22, 1, 0.36, 1)',
                  }}
                >
                  <span
                    aria-hidden="true"
                    style={{
                      width: 22,
                      height: 22,
                      borderRadius: 999,
                      border: `1.8px solid ${proj.completed ? '#10B981' : '#475569'}`,
                      background: proj.completed ? '#10B981' : 'transparent',
                      color: proj.completed ? '#05130E' : 'transparent',
                      display: 'flex',
                      alignItems: 'center',
                      justifyContent: 'center',
                      flexShrink: 0,
                      transform: proj.completed ? 'scale(1.04)' : 'scale(1)',
                      transition: 'all 220ms cubic-bezier(0.22, 1, 0.36, 1)',
                    }}
                  >
                    <Check size={13} strokeWidth={3.2} />
                  </span>

                  <span
                    className="project-action-text"
                    style={{
                      fontSize: 12.5,
                      fontWeight: 500,
                      color: proj.completed ? '#94A3B8' : '#F8FAFC',
                      textDecoration: proj.completed ? 'line-through' : 'none',
                      lineHeight: 1.38,
                    }}
                  >
                    {isBusy ? 'Validation…' : proj.next_action}
                  </span>
                </button>

                {/* Built-in 15-Minute Focus Sprint Timer + Smart Contextual CTA */}
                {isFocusTarget && focusTimer ? (
                  <div
                    className={`focus-timer-bar ${focusTimer.running ? 'focus-timer-active' : ''}`}
                    style={{
                      padding: '9px 11px',
                      borderRadius: 12,
                      background: focusTimer.finished
                        ? 'rgba(16, 185, 129, 0.14)'
                        : 'rgba(10, 15, 29, 0.85)',
                      border: `1px solid ${
                        focusTimer.running || focusTimer.finished
                          ? 'rgba(16, 185, 129, 0.42)'
                          : '#26324D'
                      }`,
                      display: 'flex',
                      flexDirection: 'column',
                      gap: 7,
                    }}
                  >
                    <div
                      style={{
                        display: 'flex',
                        alignItems: 'center',
                        justifyContent: 'space-between',
                        gap: 8,
                      }}
                    >
                      <div style={{ display: 'flex', alignItems: 'center', gap: 7 }}>
                        <span
                          style={{
                            width: 7,
                            height: 7,
                            borderRadius: 999,
                            background: focusTimer.running ? '#10B981' : '#F59E0B',
                            boxShadow: focusTimer.running ? '0 0 0 3px rgba(16, 185, 129, 0.22)' : 'none',
                          }}
                        />
                        <span
                          className="mono tabular-nums"
                          style={{
                            fontSize: 14,
                            fontWeight: 700,
                            color: focusTimer.finished ? '#10B981' : '#F8FAFC',
                          }}
                        >
                          {focusTimer.finished ? 'Sprint terminé ✓' : formatCountdown(focusTimer.remainingSec)}
                        </span>
                        {!focusTimer.finished && (
                          <span style={{ fontSize: 11, color: '#94A3B8' }}>
                            {focusTimer.running ? 'Focus en cours' : 'En pause'}
                          </span>
                        )}
                      </div>

                      <div style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
                        <button
                          type="button"
                          aria-label={focusTimer.running ? 'Mettre en pause' : 'Reprendre le sprint'}
                          onClick={toggleFocusRunning}
                          style={{
                            width: 28,
                            height: 28,
                            borderRadius: 8,
                            background: focusTimer.running
                              ? 'rgba(245, 158, 11, 0.16)'
                              : 'rgba(16, 185, 129, 0.18)',
                            border: `1px solid ${
                              focusTimer.running
                                ? 'rgba(245, 158, 11, 0.36)'
                                : 'rgba(16, 185, 129, 0.36)'
                            }`,
                            color: focusTimer.running ? '#F59E0B' : '#10B981',
                            display: 'flex',
                            alignItems: 'center',
                            justifyContent: 'center',
                            cursor: 'pointer',
                          }}
                        >
                          {focusTimer.running ? <Pause size={13} /> : <Play size={13} />}
                        </button>

                        <button
                          type="button"
                          aria-label="Réinitialiser 15 minutes"
                          onClick={resetFocusSprint}
                          style={{
                            width: 28,
                            height: 28,
                            borderRadius: 8,
                            background: '#151D2F',
                            border: '1px solid #26324D',
                            color: '#94A3B8',
                            display: 'flex',
                            alignItems: 'center',
                            justifyContent: 'center',
                            cursor: 'pointer',
                          }}
                        >
                          <RotateCcw size={12} />
                        </button>

                        <button
                          type="button"
                          aria-label="Fermer le minuteur"
                          onClick={closeFocusSprint}
                          style={{
                            width: 28,
                            height: 28,
                            borderRadius: 8,
                            background: 'transparent',
                            border: '1px solid transparent',
                            color: '#64748B',
                            display: 'flex',
                            alignItems: 'center',
                            justifyContent: 'center',
                            cursor: 'pointer',
                          }}
                        >
                          <X size={13} />
                        </button>
                      </div>
                    </div>

                    <div
                      style={{
                        height: 3,
                        borderRadius: 999,
                        background: '#151D2F',
                        overflow: 'hidden',
                      }}
                    >
                      <div
                        style={{
                          width: `${focusElapsedPct}%`,
                          height: '100%',
                          background: '#10B981',
                          transition: 'width 900ms linear',
                        }}
                      />
                    </div>
                  </div>
                ) : (
                  <div
                    style={{
                      display: 'flex',
                      alignItems: 'center',
                      justifyContent: 'space-between',
                      gap: 8,
                      flexWrap: 'wrap',
                    }}
                  >
                    {!proj.completed ? (
                      <button
                        type="button"
                        id={`btn-focus-${proj.project_id}`}
                        className="micro-btn"
                        onClick={() => startFocusSprint(proj.project_id)}
                        style={{
                          display: 'inline-flex',
                          alignItems: 'center',
                          gap: 5,
                          height: 28,
                          padding: '0 10px',
                          borderRadius: 999,
                          background: '#151D2F',
                          border: '1px solid #26324D',
                          color: '#CBD5E1',
                          fontSize: 11.5,
                          fontWeight: 600,
                          cursor: 'pointer',
                        }}
                      >
                        <Timer size={12} color="#10B981" />
                        <span>Focus 15m</span>
                      </button>
                    ) : (
                      <span
                        style={{
                          fontSize: 11.5,
                          fontWeight: 600,
                          color: '#10B981',
                          display: 'inline-flex',
                          alignItems: 'center',
                          gap: 5,
                        }}
                      >
                        <Check size={12} />
                        Action validée
                      </span>
                    )}

                    {contextualAction && onTriggerIntent && (
                      <button
                        type="button"
                        id={`btn-project-intent-${proj.project_id}`}
                        onClick={() => onTriggerIntent(contextualAction.command)}
                        style={{
                          display: 'inline-flex',
                          alignItems: 'center',
                          gap: 5,
                          height: 28,
                          padding: '0 10px',
                          borderRadius: 999,
                          background: 'rgba(59, 130, 246, 0.13)',
                          border: '1px solid rgba(59, 130, 246, 0.34)',
                          color: '#60A5FA',
                          fontSize: 11.5,
                          fontWeight: 600,
                          cursor: 'pointer',
                        }}
                      >
                        <Sparkles size={11} />
                        <span>{contextualAction.label}</span>
                        <ArrowUpRight size={12} />
                      </button>
                    )}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </div>
    </article>
  );
};
