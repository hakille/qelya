import React, { useEffect, useState } from 'react';
import {
  AlertTriangle,
  CheckCircle2,
  Database,
  ExternalLink,
  RotateCcw,
  Shield,
  ShieldCheck,
  Sparkles,
  XCircle,
} from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';

export interface PermissionGateCard {
  request_id: string;
  domain: string;
  app_name: string;
  action_title: string;
  reasoning: string;
  impact_summary: string;
  risk_level: string;
  reversible: boolean;
  data_accessed: string[];
  current_autonomy_level: number;
  status: string;
  action_command: string;
}

export type PermissionDecision = 'approve_once' | 'approve_always_domain' | 'deny';

export interface PermissionGateViewProps {
  data: PermissionGateCard;
  onResolvePermission?: (
    requestId: string,
    decision: PermissionDecision
  ) => Promise<void> | void;
}

type ResolvedState = 'pending' | 'approved_once' | 'approved_always' | 'denied';

function normalizeStatus(raw: string): ResolvedState {
  const s = raw.trim().toLowerCase();
  if (s === 'pending' || s.includes('attente')) return 'pending';
  if (
    s === 'approved_always' ||
    s === 'approve_always_domain' ||
    s.includes('toujours') ||
    s.includes('autonomie')
  ) {
    return 'approved_always';
  }
  if (s === 'approved_once' || s === 'approve_once' || s.includes('autoris')) {
    return 'approved_once';
  }
  if (s === 'denied' || s === 'deny' || s.includes('refus')) {
    return 'denied';
  }
  return 'pending';
}

function normalizeRisk(raw: string): { label: string; tone: 'low' | 'moderate' | 'high' } {
  const r = raw.trim().toLowerCase();
  if (r === 'low' || r.includes('faible')) {
    return { label: 'Faible', tone: 'low' };
  }
  if (r === 'high' || r.includes('élev') || r.includes('elev')) {
    return { label: 'Élevé', tone: 'high' };
  }
  return { label: 'Modéré', tone: 'moderate' };
}

export const PermissionGateView: React.FC<PermissionGateViewProps> = ({
  data,
  onResolvePermission,
}) => {
  const [resolved, setResolved] = useState<ResolvedState>(() => normalizeStatus(data.status));
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setResolved(normalizeStatus(data.status));
  }, [data.request_id, data.status]);

  const risk = normalizeRisk(data.risk_level);

  const handleDecision = async (decision: PermissionDecision) => {
    if (busy || resolved !== 'pending') return;
    setBusy(true);

    const nextState: ResolvedState =
      decision === 'approve_once'
        ? 'approved_once'
        : decision === 'approve_always_domain'
          ? 'approved_always'
          : 'denied';

    if (decision === 'deny') {
      tactileFeedback.playFreezeThud();
    } else {
      tactileFeedback.playSuccessPop();
    }

    try {
      await onResolvePermission?.(data.request_id, decision);
      setResolved(nextState);
    } finally {
      setBusy(false);
    }
  };

  return (
    <section
      className={`perm-card perm-card--${resolved}`}
      id={`primitive-permission-gate-${data.request_id}`}
      aria-label={`Autorisation requise : ${data.action_title}`}
    >
      {/* Top header: App & Domain + Risk badge */}
      <div className="perm-header">
        <div className="perm-app-block">
          <span className={`perm-shield-icon perm-shield-icon--${risk.tone}`} aria-hidden="true">
            {risk.tone === 'low' ? <ShieldCheck size={15} /> : <Shield size={15} />}
          </span>
          <div className="perm-app-meta">
            <span className="perm-app-name">{data.app_name}</span>
            <span className="perm-domain-line">
              {data.domain}
              <span className="perm-dot">·</span>
              <span className="tabular-nums">Autonomie {data.current_autonomy_level}/3</span>
            </span>
          </div>
        </div>

        <span className={`perm-risk-badge perm-risk-badge--${risk.tone}`}>
          {risk.tone === 'high' && <AlertTriangle size={11} />}
          <span>Risque {risk.label}</span>
        </span>
      </div>

      {/* Proposed action */}
      <div className="perm-block perm-block--action">
        <span className="perm-block-label">Action proposée</span>
        <div className="perm-action-title">{data.action_title}</div>
      </div>

      {/* Explainable reasoning & impact */}
      <div className="perm-explain-grid">
        <div className="perm-block">
          <span className="perm-block-label">Pourquoi l&apos;IA propose cela</span>
          <p className="perm-block-text">{data.reasoning}</p>
        </div>

        <div className="perm-block">
          <span className="perm-block-label">Impact</span>
          <p className="perm-block-text">{data.impact_summary}</p>
        </div>
      </div>

      {/* Data accessed chips + Reversibility indicator */}
      <div className="perm-meta-strip">
        {data.data_accessed.length > 0 && (
          <div className="perm-data-group">
            <span className="perm-data-heading">
              <Database size={11} />
              Données consultées
            </span>
            <div className="perm-data-chips">
              {data.data_accessed.map((item, idx) => (
                <span key={`${item}-${idx}`} className="perm-data-chip">
                  {item}
                </span>
              ))}
            </div>
          </div>
        )}

        <div
          className={`perm-reversibility ${
            data.reversible ? 'perm-reversibility--safe' : 'perm-reversibility--ext'
          }`}
        >
          {data.reversible ? (
            <>
              <RotateCcw size={12} />
              <span>Réversible • Annulation possible</span>
            </>
          ) : (
            <>
              <ExternalLink size={12} />
              <span>Action externe</span>
            </>
          )}
        </div>
      </div>

      {/* Decision buttons OR resolved confirmation badge */}
      {resolved === 'pending' ? (
        <div className="perm-actions">
          <button
            type="button"
            className="perm-btn perm-btn--primary"
            disabled={busy}
            onClick={() => void handleDecision('approve_once')}
          >
            <CheckCircle2 size={15} />
            <span>Autoriser une fois</span>
          </button>

          <button
            type="button"
            className="perm-btn perm-btn--always"
            disabled={busy}
            onClick={() => void handleDecision('approve_always_domain')}
          >
            <Sparkles size={14} />
            <span className="perm-btn-always-text">
              <span>Toujours autoriser</span>
              <span className="perm-btn-always-hint">
                Active l&apos;autonomie sur « {data.domain} »
              </span>
            </span>
          </button>

          <button
            type="button"
            className="perm-btn perm-btn--deny"
            disabled={busy}
            onClick={() => void handleDecision('deny')}
          >
            <XCircle size={14} />
            <span>Refuser</span>
          </button>
        </div>
      ) : (
        <div className={`perm-resolved perm-resolved--${resolved}`} role="status">
          {resolved === 'approved_once' && (
            <>
              <CheckCircle2 size={16} />
              <div className="perm-resolved-copy">
                <span className="perm-resolved-title">Autorisé ✓</span>
                <span className="perm-resolved-sub">
                  Action validée pour cette demande uniquement.
                </span>
              </div>
            </>
          )}
          {resolved === 'approved_always' && (
            <>
              <ShieldCheck size={16} />
              <div className="perm-resolved-copy">
                <span className="perm-resolved-title">Autonomie accordée ✓</span>
                <span className="perm-resolved-sub">
                  Le domaine « {data.domain} » est désormais autorisé automatiquement.
                </span>
              </div>
            </>
          )}
          {resolved === 'denied' && (
            <>
              <XCircle size={16} />
              <div className="perm-resolved-copy">
                <span className="perm-resolved-title">Refusé</span>
                <span className="perm-resolved-sub">
                  Aucune modification n&apos;a été effectuée.
                </span>
              </div>
            </>
          )}
        </div>
      )}
    </section>
  );
};
