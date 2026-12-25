import React, { useEffect, useMemo, useState } from 'react';
import { createPortal } from 'react-dom';
import {
  Blocks,
  Calendar,
  Check,
  ChevronDown,
  ChevronUp,
  Clock,
  CreditCard,
  Eye,
  Fingerprint,
  Loader2,
  Mail,
  Play,
  Plus,
  RotateCcw,
  ShieldCheck,
  Sliders,
  Sparkles,
  X,
  Zap,
} from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';
import type { CreateRoutinePayload, ProactiveRoutineDto } from '../../lib/types';

export type AutonomyTabKey = 'autonomy' | 'routines';

export type AutonomyLevelNum = 0 | 1 | 2 | 3;

/**
 * Accepts both numeric levels (0..3) and Rust `liquid_proactive::AutonomyLevel` enum strings.
 */
export type AutonomyLevelWire =
  | AutonomyLevelNum
  | 'Observer'
  | 'AskEveryTime'
  | 'AutoSafe'
  | 'AutoTrusted'
  | 'observer'
  | 'ask_every_time'
  | 'auto_safe'
  | 'auto_trusted';

export type AutonomyDomainKey =
  | 'finances'
  | 'agenda'
  | 'messages'
  | 'apps_mcp'
  | 'proactive';

export type ActionRiskLevel = 'low' | 'moderate' | 'high';

export type PermissionDecisionValue =
  | 'approve_once'
  | 'approve_always_domain'
  | 'deny';

export type PermissionStatusValue =
  | 'pending'
  | 'approved_once'
  | 'approved_always'
  | 'denied';

/**
 * Matches Rust `liquid_proactive::AutonomyPolicy`.
 */
export interface AutonomyPolicyDto {
  global_level: AutonomyLevelWire;
  domain_levels: Partial<Record<AutonomyDomainKey, AutonomyLevelWire>>;
}

/**
 * Matches Rust `liquid_proactive::PermissionRequest`.
 */
export interface PermissionRequestDto {
  request_id: string;
  card_id?: number;
  domain: AutonomyDomainKey;
  app_name: string;
  action_title: string;
  reasoning: string;
  impact_summary: string;
  risk: ActionRiskLevel;
  reversible: boolean;
  data_accessed: string[];
  autonomy_level_at_request: AutonomyLevelWire;
  status: PermissionStatusValue;
  action_command: string;
  created_at_epoch_ms: number;
  resolved_at_epoch_ms?: number | null;
}

/**
 * Matches Rust `liquid_proactive::AuditLogEntry`.
 */
export interface AuditLogEntryDto {
  audit_id: string;
  /** Optional alias supported for flexible integration */
  id?: string;
  timestamp_epoch_ms: number;
  domain: AutonomyDomainKey;
  app_name: string;
  action_title: string;
  action_command: string;
  autonomy_level: AutonomyLevelWire;
  outcome: string;
  can_undo: boolean;
  rolled_back: boolean;
  rolled_back_at_epoch_ms?: number | null;
  request_id?: string | null;
}

export interface UpdateAutonomyPayload {
  global_level?: AutonomyLevelNum;
  domain?: AutonomyDomainKey;
  level?: AutonomyLevelNum;
}

export interface AutonomyCenterSheetProps {
  open: boolean;
  initialTab?: AutonomyTabKey;
  onClose: () => void;
  policy: AutonomyPolicyDto;
  pendingPermissions: PermissionRequestDto[];
  auditLog: AuditLogEntryDto[];
  routines?: ProactiveRoutineDto[];
  busyActionId?: string | null;
  busyRoutineId?: string | null;
  onUpdateAutonomy: (payload: UpdateAutonomyPayload) => void | Promise<void>;
  onResolvePermission?: (
    requestId: string,
    decision: PermissionDecisionValue
  ) => void | Promise<void>;
  onUndoAudit: (auditId: string) => void | Promise<void>;
  onToggleRoutine?: (routineId: string, enabled: boolean) => void | Promise<void>;
  onCreateRoutine?: (payload: CreateRoutinePayload) => void | Promise<void>;
  onRunRoutine?: (routineId: string) => void | Promise<void>;
}

interface LevelOptionMeta {
  level: AutonomyLevelNum;
  title: string;
  shortLabel: string;
  description: string;
  icon: React.ReactNode;
}

const AUTONOMY_LEVELS: LevelOptionMeta[] = [
  {
    level: 0,
    title: 'Observer',
    shortLabel: 'Observer',
    description: 'Propose des cartes sans jamais agir',
    icon: <Eye size={14} />,
  },
  {
    level: 1,
    title: 'Demander',
    shortLabel: 'Demander',
    description: 'Explique et demande validation avant chaque action',
    icon: <ShieldCheck size={14} />,
  },
  {
    level: 2,
    title: 'Encadré',
    shortLabel: 'Encadré',
    description: 'Exécute seul les actions réversibles sûres',
    icon: <Sliders size={14} />,
  },
  {
    level: 3,
    title: 'Pilote Proactif',
    shortLabel: 'Pilote',
    description: 'Agit proactivement avec annulation en 1 clic',
    icon: <Zap size={14} />,
  },
];

interface DomainMeta {
  key: AutonomyDomainKey;
  label: string;
  icon: React.ReactNode;
}

const DOMAIN_ITEMS: DomainMeta[] = [
  { key: 'finances', label: 'Finances', icon: <CreditCard size={14} /> },
  { key: 'agenda', label: 'Agenda', icon: <Calendar size={14} /> },
  { key: 'messages', label: 'Messages', icon: <Mail size={14} /> },
  { key: 'apps_mcp', label: 'Apps connectées', icon: <Blocks size={14} /> },
  { key: 'proactive', label: 'Proactivité', icon: <Sparkles size={14} /> },
];

export function normalizeAutonomyLevel(raw: AutonomyLevelWire | undefined): AutonomyLevelNum {
  if (raw === 0 || raw === 'Observer' || raw === 'observer') return 0;
  if (raw === 1 || raw === 'AskEveryTime' || raw === 'ask_every_time') return 1;
  if (raw === 2 || raw === 'AutoSafe' || raw === 'auto_safe') return 2;
  if (raw === 3 || raw === 'AutoTrusted' || raw === 'auto_trusted') return 3;
  return 1;
}

function getLevelShortLabel(level: AutonomyLevelNum): string {
  return AUTONOMY_LEVELS[level]?.title ?? 'Demander';
}

function getDomainMeta(domain: AutonomyDomainKey): DomainMeta {
  return DOMAIN_ITEMS.find((d) => d.key === domain) ?? DOMAIN_ITEMS[4];
}

function formatAuditTime(epochMs: number): string {
  if (!Number.isFinite(epochMs) || epochMs <= 0) return 'À l’instant';
  try {
    return new Date(epochMs).toLocaleTimeString('fr-FR', {
      hour: '2-digit',
      minute: '2-digit',
    });
  } catch {
    return 'Récent';
  }
}

function formatOutcomeBadge(entry: AuditLogEntryDto): {
  label: string;
  className: string;
} {
  if (entry.rolled_back) {
    return { label: 'Annulée', className: 'badge badge--neutral' };
  }
  const lower = entry.outcome.toLowerCase();
  if (lower.includes('biometric') || lower.includes('pay')) {
    return { label: 'Verrou 800 ms', className: 'badge badge--finance' };
  }
  if (lower.includes('denied') || lower.includes('refus')) {
    return { label: 'Refusée', className: 'badge badge--alert' };
  }
  if (lower.includes('approved') || lower.includes('approuv')) {
    return { label: 'Approuvée', className: 'badge badge--action' };
  }
  if (lower.includes('auto') || lower.includes('exec')) {
    return { label: 'Exécutée', className: 'badge badge--finance' };
  }
  return { label: entry.outcome || 'Enregistrée', className: 'badge badge--neutral' };
}

function formatRiskBadge(risk: ActionRiskLevel): { label: string; className: string } {
  if (risk === 'high') return { label: 'Risque élevé', className: 'badge badge--alert' };
  if (risk === 'moderate') return { label: 'Risque modéré', className: 'badge badge--alert' };
  return { label: 'Risque faible', className: 'badge badge--finance' };
}

export const AutonomyCenterSheet: React.FC<AutonomyCenterSheetProps> = ({
  open,
  initialTab = 'autonomy',
  onClose,
  policy,
  pendingPermissions,
  auditLog,
  routines = [],
  busyActionId = null,
  busyRoutineId = null,
  onUpdateAutonomy,
  onResolvePermission,
  onUndoAudit,
  onToggleRoutine,
  onCreateRoutine,
  onRunRoutine,
}) => {
  const [activeTab, setActiveTab] = useState<AutonomyTabKey>(initialTab);
  const [updatingKey, setUpdatingKey] = useState<string | null>(null);
  const [resolvingId, setResolvingId] = useState<string | null>(null);
  const [undoingId, setUndoingId] = useState<string | null>(null);
  const [togglingRoutineId, setTogglingRoutineId] = useState<string | null>(null);
  const [runningRoutineId, setRunningRoutineId] = useState<string | null>(null);

  // "+ Nouvelle routine" inline form state
  const [createExpanded, setCreateExpanded] = useState(false);
  const [newTitle, setNewTitle] = useState('');
  const [newTrigger, setNewTrigger] = useState('Chaque matin • 08h30');
  const [newAction, setNewAction] = useState('');
  const [newDomain, setNewDomain] = useState<AutonomyDomainKey>('proactive');
  const [creatingRoutine, setCreatingRoutine] = useState(false);

  useEffect(() => {
    if (open) {
      setActiveTab(initialTab);
    }
  }, [open, initialTab]);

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

  const globalLevel = useMemo(
    () => normalizeAutonomyLevel(policy?.global_level),
    [policy?.global_level]
  );

  const activePending = useMemo(
    () => pendingPermissions.filter((req) => req.status === 'pending'),
    [pendingPermissions]
  );

  const sortedAudit = useMemo(
    () => [...auditLog].sort((a, b) => b.timestamp_epoch_ms - a.timestamp_epoch_ms),
    [auditLog]
  );

  const activeRoutinesCount = useMemo(
    () => routines.filter((r) => r.enabled).length,
    [routines]
  );

  if (!open) return null;

  const handleSelectGlobal = async (level: AutonomyLevelNum) => {
    if (updatingKey === `global-${level}`) return;
    tactileFeedback.playTap('medium');
    setUpdatingKey(`global-${level}`);
    try {
      await onUpdateAutonomy({ global_level: level });
    } finally {
      setUpdatingKey(null);
    }
  };

  const handleSelectDomain = async (domain: AutonomyDomainKey, level: AutonomyLevelNum) => {
    const key = `${domain}-${level}`;
    if (updatingKey === key) return;
    tactileFeedback.playTap('light');
    setUpdatingKey(key);
    try {
      await onUpdateAutonomy({ domain, level });
    } finally {
      setUpdatingKey(null);
    }
  };

  const handleResolve = async (
    requestId: string,
    decision: PermissionDecisionValue
  ) => {
    if (!onResolvePermission || resolvingId === requestId) return;
    tactileFeedback.playTap('medium');
    setResolvingId(requestId);
    try {
      await onResolvePermission(requestId, decision);
      if (decision !== 'deny') {
        tactileFeedback.playSuccessPop();
      }
    } finally {
      setResolvingId(null);
    }
  };

  const handleUndo = async (entry: AuditLogEntryDto) => {
    const id = entry.audit_id || entry.id || '';
    if (!id || !entry.can_undo || entry.rolled_back || undoingId === id) return;
    tactileFeedback.playFreezeThud();
    setUndoingId(id);
    try {
      await onUndoAudit(id);
    } finally {
      setUndoingId(null);
    }
  };

  const handleToggleRoutine = async (routine: ProactiveRoutineDto) => {
    if (!onToggleRoutine || togglingRoutineId === routine.routine_id) return;
    tactileFeedback.playTap('light');
    setTogglingRoutineId(routine.routine_id);
    try {
      await onToggleRoutine(routine.routine_id, !routine.enabled);
    } finally {
      setTogglingRoutineId(null);
    }
  };

  const handleRunRoutine = async (routineId: string) => {
    if (!onRunRoutine || runningRoutineId === routineId) return;
    tactileFeedback.playTap('medium');
    setRunningRoutineId(routineId);
    try {
      await onRunRoutine(routineId);
      tactileFeedback.playSuccessPop();
    } finally {
      setRunningRoutineId(null);
    }
  };

  const handleCreateRoutineSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const title = newTitle.trim();
    const trigger_label = newTrigger.trim() || 'Surveillance continue';
    const action_summary = newAction.trim();
    if (!title || !action_summary || !onCreateRoutine || creatingRoutine) return;

    tactileFeedback.playTap('medium');
    setCreatingRoutine(true);
    try {
      await onCreateRoutine({
        title,
        trigger_label,
        action_summary,
        domain: newDomain,
      });
      tactileFeedback.playSuccessPop();
      setNewTitle('');
      setNewTrigger('Chaque matin • 08h30');
      setNewAction('');
      setNewDomain('proactive');
      setCreateExpanded(false);
    } finally {
      setCreatingRoutine(false);
    }
  };

  const portalTarget =
    (typeof document !== 'undefined' &&
      (document.getElementById('liquid-os-chassis') ?? document.body)) ||
    null;

  const sheetNode = (
    <div
      className="sheet-backdrop"
      id="autonomy-center-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Autonomie et Routines Proactives"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="liquid-sheet hub-sheet" id="autonomy-center-sheet">
        <div className="sheet-drag-handle" aria-hidden="true" />

        <div className="sheet-header">
          <div className="hub-sheet__header-meta">
            <div className="hub-sheet__title-row">
              <div className="sheet-title">Autonomie &amp; Routines IA</div>
              <span className="badge badge--action">
                Niveau {globalLevel} · {getLevelShortLabel(globalLevel)}
              </span>
            </div>
            <div className="sheet-subtitle">
              Contrôlez précisément ce que votre assistant propose, anticipe ou exécute.
            </div>
          </div>

          <button
            type="button"
            id="btn-close-autonomy-center"
            className="sheet-close-btn"
            onClick={() => {
              tactileFeedback.playTap('light');
              onClose();
            }}
            aria-label="Fermer Autonomie IA"
          >
            <X size={16} />
          </button>
        </div>

        {/* Segmented Tab Switch: Autonomie & Audit | Routines Proactives */}
        <div className="autonomy-hub__tab-wrap">
          <div className="quickpay-tabs" role="tablist" aria-label="Sections Autonomie IA">
            <button
              type="button"
              role="tab"
              id="tab-autonomy-audit"
              aria-selected={activeTab === 'autonomy'}
              className={`quickpay-tab${activeTab === 'autonomy' ? ' is-active' : ''}`}
              onClick={() => {
                tactileFeedback.playTap('light');
                setActiveTab('autonomy');
              }}
            >
              <span>Autonomie &amp; Audit</span>
            </button>
            <button
              type="button"
              role="tab"
              id="tab-autonomy-routines"
              aria-selected={activeTab === 'routines'}
              className={`quickpay-tab${activeTab === 'routines' ? ' is-active' : ''}`}
              onClick={() => {
                tactileFeedback.playTap('light');
                setActiveTab('routines');
              }}
            >
              <span>Routines Proactives</span>
              {activeRoutinesCount > 0 && (
                <span className="autonomy-hub__tab-pill tabular-nums">{activeRoutinesCount}</span>
              )}
            </button>
          </div>
        </div>

        <div className="sheet-body">
          {activeTab === 'autonomy' ? (
            <>
              {/* 4-Level Visual Autonomy Selector */}
              <section className="hub-section" aria-label="Niveau global d'autonomie">
                <div className="hub-section__head">
                  <span className="hub-section__title">Niveau global</span>
                  <span className="hub-section__count">4 paliers</span>
                </div>

                <div className="autonomy-hub__levels" role="radiogroup" aria-label="Niveau global d'autonomie">
                  {AUTONOMY_LEVELS.map((opt) => {
                    const selected = globalLevel === opt.level;
                    const isProactive = opt.level === 3;
                    return (
                      <button
                        key={opt.level}
                        type="button"
                        role="radio"
                        aria-checked={selected}
                        id={`btn-autonomy-level-${opt.level}`}
                        className={`autonomy-hub__level-card${isProactive ? ' autonomy-hub__level-card--proactive' : ''}${selected ? ' is-selected' : ''}`}
                        onClick={() => void handleSelectGlobal(opt.level)}
                      >
                        <div className="autonomy-hub__level-head">
                          <span className="autonomy-hub__level-num">{opt.level}</span>
                          <span style={{ color: selected ? 'var(--text-primary)' : 'var(--text-muted)' }}>
                            {opt.icon}
                          </span>
                        </div>
                        <div className="autonomy-hub__level-title">{opt.title}</div>
                        <div className="autonomy-hub__level-desc">{opt.description}</div>
                      </button>
                    );
                  })}
                </div>
              </section>

              {/* Permanent Emerald Payment Trust Shield Callout */}
              <div className="autonomy-hub__shield" role="note" aria-label="Règle de sécurité des paiements">
                <div className="autonomy-hub__shield-icon" aria-hidden="true">
                  <Fingerprint size={17} />
                </div>
                <div className="autonomy-hub__shield-text">
                  <strong>Règle d&apos;or Paiements :</strong> Tout mouvement d&apos;argent exige
                  toujours votre maintien biométrique 800 ms, quel que soit le niveau
                  d&apos;autonomie.
                </div>
              </div>

              {/* Pending Permissions Queue (if any) */}
              {activePending.length > 0 && (
                <section className="hub-section" aria-label="Demandes en attente">
                  <div className="hub-section__head">
                    <span className="hub-section__title">Demandes en attente</span>
                    <span className="badge badge--alert tabular-nums">
                      {activePending.length} à valider
                    </span>
                  </div>

                  <div className="autonomy-hub__pending-list">
                    {activePending.map((req) => {
                      const risk = formatRiskBadge(req.risk);
                      const isBusy =
                        resolvingId === req.request_id || busyActionId === req.request_id;
                      return (
                        <article
                          key={req.request_id}
                          className="autonomy-hub__pending-card"
                          data-request-id={req.request_id}
                        >
                          <div className="autonomy-hub__pending-head">
                            <span className="badge badge--neutral">{req.app_name}</span>
                            <span className={risk.className}>{risk.label}</span>
                          </div>
                          <div className="autonomy-hub__pending-title">{req.action_title}</div>
                          <div className="autonomy-hub__pending-reason">
                            {req.impact_summary || req.reasoning}
                          </div>

                          {onResolvePermission && (
                            <div className="autonomy-hub__pending-actions">
                              <button
                                type="button"
                                className="autonomy-hub__mini-btn autonomy-hub__mini-btn--approve"
                                disabled={isBusy}
                                onClick={() => void handleResolve(req.request_id, 'approve_once')}
                              >
                                {isBusy ? (
                                  <Loader2 size={12} className="hub-spin" />
                                ) : (
                                  <Check size={12} />
                                )}
                                <span>Autoriser</span>
                              </button>

                              <button
                                type="button"
                                className="autonomy-hub__mini-btn autonomy-hub__mini-btn--always"
                                disabled={isBusy}
                                onClick={() =>
                                  void handleResolve(req.request_id, 'approve_always_domain')
                                }
                              >
                                <span>Toujours ce domaine</span>
                              </button>

                              <button
                                type="button"
                                className="autonomy-hub__mini-btn autonomy-hub__mini-btn--deny"
                                disabled={isBusy}
                                onClick={() => void handleResolve(req.request_id, 'deny')}
                              >
                                <span>Refuser</span>
                              </button>
                            </div>
                          )}
                        </article>
                      );
                    })}
                  </div>
                </section>
              )}

              {/* Per-Domain Autonomy Matrix */}
              <section className="hub-section" aria-label="Réglages par domaine">
                <div className="hub-section__head">
                  <span className="hub-section__title">Réglages par domaine</span>
                  <span className="hub-section__count">0 · 1 · 2 · 3</span>
                </div>

                <div className="autonomy-hub__domains">
                  {DOMAIN_ITEMS.map((item) => {
                    const domainLevel = normalizeAutonomyLevel(
                      policy?.domain_levels?.[item.key] ?? policy?.global_level
                    );
                    return (
                      <div key={item.key} className="autonomy-hub__domain-row">
                        <div className="autonomy-hub__domain-left">
                          <div className="autonomy-hub__domain-icon" aria-hidden="true">
                            {item.icon}
                          </div>
                          <div>
                            <div className="autonomy-hub__domain-label">{item.label}</div>
                            <div className="autonomy-hub__domain-sub">
                              {getLevelShortLabel(domainLevel)}
                            </div>
                          </div>
                        </div>

                        <div
                          className="autonomy-hub__seg"
                          role="radiogroup"
                          aria-label={`Autonomie ${item.label}`}
                        >
                          {([0, 1, 2, 3] as AutonomyLevelNum[]).map((lvl) => {
                            const active = domainLevel === lvl;
                            return (
                              <button
                                key={lvl}
                                type="button"
                                role="radio"
                                aria-checked={active}
                                aria-label={`${item.label} : niveau ${lvl} (${getLevelShortLabel(lvl)})`}
                                title={`${lvl} — ${getLevelShortLabel(lvl)}`}
                                className={`autonomy-hub__seg-btn${lvl === 3 ? ' autonomy-hub__seg-btn--l3' : ''}${active ? ' is-active' : ''}`}
                                onClick={() => void handleSelectDomain(item.key, lvl)}
                              >
                                {lvl}
                              </button>
                            );
                          })}
                        </div>
                      </div>
                    );
                  })}
                </div>
              </section>

              {/* Chronological AI Action Audit Log with 1-Click Undo */}
              <section className="hub-section" aria-label="Journal des actions IA">
                <div className="hub-section__head">
                  <span className="hub-section__title">Journal des actions IA</span>
                  <span className="hub-section__count">
                    {sortedAudit.length} {sortedAudit.length > 1 ? 'entrées' : 'entrée'}
                  </span>
                </div>

                {sortedAudit.length === 0 ? (
                  <div className="hub-empty-box">
                    Aucune action exécutée pour le moment. Chaque action préparée ou validée
                    apparaîtra ici avec son bouton d&apos;annulation instantanée.
                  </div>
                ) : (
                  <div className="autonomy-hub__audit-list" role="list">
                    {sortedAudit.map((entry) => {
                      const auditId = entry.audit_id || entry.id || `${entry.timestamp_epoch_ms}`;
                      const badge = formatOutcomeBadge(entry);
                      const isUndoing = undoingId === auditId || busyActionId === auditId;

                      return (
                        <div
                          key={auditId}
                          role="listitem"
                          className={`autonomy-hub__audit-row${entry.rolled_back ? ' autonomy-hub__audit-row--undone' : ''}`}
                        >
                          <div className="autonomy-hub__audit-main">
                            <div className="autonomy-hub__audit-top">
                              <span className="autonomy-hub__audit-app">{entry.app_name}</span>
                              <span className="autonomy-hub__audit-time">
                                {formatAuditTime(entry.timestamp_epoch_ms)}
                              </span>
                              <span className={badge.className}>{badge.label}</span>
                            </div>
                            <div className="autonomy-hub__audit-title">{entry.action_title}</div>
                          </div>

                          {entry.can_undo && !entry.rolled_back && (
                            <button
                              type="button"
                              className="autonomy-hub__undo-btn"
                              disabled={isUndoing}
                              onClick={() => void handleUndo(entry)}
                              aria-label={`Annuler : ${entry.action_title}`}
                            >
                              {isUndoing ? (
                                <Loader2 size={12} className="hub-spin" />
                              ) : (
                                <RotateCcw size={12} />
                              )}
                              <span>Annuler</span>
                            </button>
                          )}
                        </div>
                      );
                    })}
                  </div>
                )}
              </section>
            </>
          ) : (
            <>
              {/* Routines Proactives List */}
              <section className="hub-section" aria-label="Routines proactives actives">
                <div className="hub-section__head">
                  <span className="hub-section__title">Routines automatiques</span>
                  <span className="hub-section__count">
                    {activeRoutinesCount}/{routines.length} actives
                  </span>
                </div>

                {routines.length === 0 ? (
                  <div className="hub-empty-box">
                    Aucune routine configurée. Créez votre première automatisation ci-dessous.
                  </div>
                ) : (
                  <div className="routines-hub__list" role="list">
                    {routines.map((routine) => {
                      const domainMeta = getDomainMeta(routine.domain);
                      const isToggling =
                        togglingRoutineId === routine.routine_id ||
                        busyRoutineId === routine.routine_id;
                      const isRunning =
                        runningRoutineId === routine.routine_id ||
                        busyRoutineId === routine.routine_id;

                      return (
                        <article
                          key={routine.routine_id}
                          role="listitem"
                          className={`routines-hub__card${routine.enabled ? '' : ' routines-hub__card--off'}`}
                          data-routine-id={routine.routine_id}
                        >
                          <div className="routines-hub__card-top">
                            <div
                              className={`routines-hub__icon${routine.enabled ? ' is-active' : ''}`}
                              aria-hidden="true"
                            >
                              {domainMeta.icon}
                            </div>
                            <div className="routines-hub__info">
                              <div className="routines-hub__title-row">
                                <span className="routines-hub__title">{routine.title}</span>
                              </div>
                              <div className="routines-hub__trigger">
                                <Clock size={11} aria-hidden="true" />
                                <span>{routine.trigger_label}</span>
                                <span aria-hidden="true">·</span>
                                <span>{domainMeta.label}</span>
                              </div>
                              <div className="routines-hub__summary">{routine.action_summary}</div>
                            </div>
                            <button
                              type="button"
                              id={`switch-routine-${routine.routine_id}`}
                              role="switch"
                              aria-checked={routine.enabled}
                              aria-label={`${routine.enabled ? 'Désactiver' : 'Activer'} ${routine.title}`}
                              disabled={isToggling}
                              className={`liquid-switch${routine.enabled ? ' is-on' : ''}`}
                              onClick={() => void handleToggleRoutine(routine)}
                            />
                          </div>

                          <div className="routines-hub__card-foot">
                            <span className="routines-hub__meta tabular-nums">
                              {routine.last_run_label
                                ? `Dernier lancement : ${routine.last_run_label}`
                                : 'Prête à être lancée'}
                              {routine.runs_count > 0 ? ` · ${routine.runs_count}×` : ''}
                            </span>
                            <button
                              type="button"
                              id={`btn-run-routine-${routine.routine_id}`}
                              className="routines-hub__run-btn"
                              disabled={isRunning}
                              onClick={() => void handleRunRoutine(routine.routine_id)}
                            >
                              {isRunning ? (
                                <Loader2 size={12} className="hub-spin" />
                              ) : (
                                <Play size={11} fill="currentColor" />
                              )}
                              <span>Lancer maintenant</span>
                            </button>
                          </div>
                        </article>
                      );
                    })}
                  </div>
                )}
              </section>

              {/* "+ Nouvelle routine" Inline Expandable Form */}
              <div className="apps-hub__add-box">
                <button
                  type="button"
                  id="btn-toggle-new-routine"
                  className="apps-hub__add-toggle"
                  aria-expanded={createExpanded}
                  onClick={() => {
                    tactileFeedback.playTap('light');
                    setCreateExpanded((prev) => !prev);
                  }}
                >
                  <span className="apps-hub__add-toggle-left">
                    <span className="apps-hub__add-icon" aria-hidden="true">
                      <Plus size={14} />
                    </span>
                    <span>Nouvelle routine</span>
                  </span>
                  {createExpanded ? <ChevronUp size={16} /> : <ChevronDown size={16} />}
                </button>

                {createExpanded && (
                  <form
                    className="apps-hub__add-form"
                    id="form-create-routine"
                    onSubmit={(e) => void handleCreateRoutineSubmit(e)}
                  >
                    <div className="sheet-field" style={{ marginTop: 10 }}>
                      <label className="sheet-label" htmlFor="input-routine-title">
                        Nom de la routine
                      </label>
                      <input
                        id="input-routine-title"
                        className="sheet-input"
                        type="text"
                        placeholder="ex. Point Budget Hebdomadaire"
                        value={newTitle}
                        onChange={(e) => setNewTitle(e.target.value)}
                        required
                      />
                    </div>

                    <div className="sheet-field">
                      <label className="sheet-label" htmlFor="input-routine-trigger">
                        Déclencheur
                      </label>
                      <input
                        id="input-routine-trigger"
                        className="sheet-input"
                        type="text"
                        placeholder="ex. Chaque lundi • 09h00"
                        value={newTrigger}
                        onChange={(e) => setNewTrigger(e.target.value)}
                        required
                      />
                    </div>

                    <div className="sheet-field">
                      <label className="sheet-label" htmlFor="input-routine-action">
                        Action préparée
                      </label>
                      <input
                        id="input-routine-action"
                        className="sheet-input"
                        type="text"
                        placeholder="ex. Résumer mon reste-à-vivre et mes abonnements"
                        value={newAction}
                        onChange={(e) => setNewAction(e.target.value)}
                        required
                      />
                    </div>

                    <div className="sheet-field">
                      <span className="sheet-label">Domaine</span>
                      <div className="apps-hub__cat-chips">
                        {DOMAIN_ITEMS.map((d) => (
                          <button
                            key={d.key}
                            type="button"
                            className={`apps-hub__cat-chip${newDomain === d.key ? ' is-active' : ''}`}
                            onClick={() => {
                              tactileFeedback.playTap('light');
                              setNewDomain(d.key);
                            }}
                          >
                            {d.label}
                          </button>
                        ))}
                      </div>
                    </div>

                    <button
                      type="submit"
                      id="btn-submit-new-routine"
                      className="sheet-primary-btn"
                      disabled={creatingRoutine || !newTitle.trim() || !newAction.trim()}
                    >
                      {creatingRoutine ? (
                        <Loader2 size={15} className="hub-spin" />
                      ) : (
                        <Sparkles size={14} />
                      )}
                      <span>Créer la routine</span>
                    </button>
                  </form>
                )}
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );

  return portalTarget ? createPortal(sheetNode, portalTarget) : sheetNode;
};

export default AutonomyCenterSheet;
