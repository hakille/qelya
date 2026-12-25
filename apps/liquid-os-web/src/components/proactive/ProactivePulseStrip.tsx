import React, { useEffect, useMemo, useState } from 'react';
import {
  ArrowRight,
  ChevronLeft,
  ChevronRight,
  Clock,
  CloudRain,
  CreditCard,
  Loader2,
  Mail,
  Plane,
  Shield,
  Sparkles,
  X,
} from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';

export type PulseDomainKey = 'finances' | 'agenda' | 'messages' | 'apps_mcp' | 'proactive';
export type PulseRiskLevel = 'low' | 'moderate' | 'high';
export type PulseStatusValue =
  | 'active'
  | 'snoozed'
  | 'dismissed'
  | 'awaiting_permission'
  | 'executed';

/**
 * Matches Rust `liquid_proactive::ProactivePulse` serialized JSON contract.
 */
export interface ProactivePulseDto {
  pulse_id: string;
  /** Optional alias supported for flexible integration */
  id?: string;
  title: string;
  summary: string;
  suggested_action_label: string;
  source_app: string;
  required_mcp_server?: string | null;
  domain: PulseDomainKey;
  risk: PulseRiskLevel;
  reversible: boolean;
  data_accessed: string[];
  action_command: string;
  reasoning: string;
  impact_summary: string;
  status: PulseStatusValue;
  snoozed_until_epoch_ms?: number | null;
  priority: number;
}

export interface ProactivePulseStripProps {
  pulses: ProactivePulseDto[];
  busyPulseId?: string | null;
  onActPulse: (pulseId: string) => void | Promise<void>;
  onSnoozePulse: (pulseId: string, minutes?: number) => void | Promise<void>;
  onDismissPulse: (pulseId: string) => void | Promise<void>;
  onOpenAutonomy?: () => void;
}

function resolvePulseId(pulse: ProactivePulseDto): string {
  return pulse.pulse_id || pulse.id || '';
}

function getSourceVisual(pulse: ProactivePulseDto): {
  label: string;
  dotTone: 'amber' | 'blue' | 'emerald';
  stripTone: 'alert' | 'action' | 'finance';
  ctaTone: 'default' | 'amber' | 'emerald';
  icon: React.ReactNode;
} {
  const src = pulse.source_app.toLowerCase();
  if (pulse.domain === 'finances' || src.includes('financ') || src.includes('vault')) {
    return {
      label: pulse.source_app || 'Finances',
      dotTone: 'amber',
      stripTone: 'alert',
      ctaTone: 'amber',
      icon: <CreditCard size={11} />,
    };
  }
  if (src.includes('météo') || src.includes('meteo') || src.includes('weather')) {
    return {
      label: 'Météo',
      dotTone: 'blue',
      stripTone: 'action',
      ctaTone: 'default',
      icon: <CloudRain size={11} />,
    };
  }
  if (src.includes('google') || src.includes('gmail') || pulse.domain === 'messages') {
    return {
      label: pulse.source_app || 'Google Workspace',
      dotTone: 'amber',
      stripTone: 'alert',
      ctaTone: 'default',
      icon: <Mail size={11} />,
    };
  }
  if (src.includes('vol') || src.includes('flight') || src.includes('voyage')) {
    return {
      label: 'Vols',
      dotTone: 'emerald',
      stripTone: 'finance',
      ctaTone: 'emerald',
      icon: <Plane size={11} />,
    };
  }
  const highUrgency = pulse.risk === 'high' || pulse.risk === 'moderate';
  return {
    label: pulse.source_app || 'Assistant',
    dotTone: highUrgency ? 'amber' : 'emerald',
    stripTone: highUrgency ? 'alert' : 'finance',
    ctaTone: highUrgency ? 'default' : 'emerald',
    icon: <Sparkles size={11} />,
  };
}

export const ProactivePulseStrip: React.FC<ProactivePulseStripProps> = ({
  pulses,
  busyPulseId = null,
  onActPulse,
  onSnoozePulse,
  onDismissPulse,
  onOpenAutonomy,
}) => {
  const visiblePulses = useMemo(() => {
    const filtered = pulses.filter(
      (p) => p.status === 'active' || p.status === 'awaiting_permission'
    );
    return [...filtered].sort((a, b) => (a.priority ?? 99) - (b.priority ?? 99));
  }, [pulses]);

  const [activeIndex, setActiveIndex] = useState(0);
  const [localBusyId, setLocalBusyId] = useState<string | null>(null);

  useEffect(() => {
    if (visiblePulses.length === 0) {
      setActiveIndex(0);
      return;
    }
    if (activeIndex >= visiblePulses.length) {
      setActiveIndex(0);
    }
  }, [visiblePulses.length, activeIndex]);

  if (visiblePulses.length === 0) {
    return null;
  }

  const safeIndex = Math.min(activeIndex, visiblePulses.length - 1);
  const activePulse = visiblePulses[safeIndex];
  const pulseId = resolvePulseId(activePulse);
  const isBusy = busyPulseId === pulseId || localBusyId === pulseId;
  const visual = getSourceVisual(activePulse);
  const hasMultiple = visiblePulses.length > 1;

  const handlePrev = () => {
    tactileFeedback.playTap('light');
    setActiveIndex((idx) => (idx - 1 + visiblePulses.length) % visiblePulses.length);
  };

  const handleNext = () => {
    tactileFeedback.playTap('light');
    setActiveIndex((idx) => (idx + 1) % visiblePulses.length);
  };

  const handleAct = async () => {
    if (isBusy || !pulseId) return;
    tactileFeedback.playTap('medium');
    setLocalBusyId(pulseId);
    try {
      await onActPulse(pulseId);
    } finally {
      setLocalBusyId(null);
    }
  };

  const handleSnooze = async () => {
    if (isBusy || !pulseId) return;
    tactileFeedback.playTap('light');
    setLocalBusyId(pulseId);
    try {
      await onSnoozePulse(pulseId, 30);
    } finally {
      setLocalBusyId(null);
    }
  };

  const handleDismiss = async () => {
    if (isBusy || !pulseId) return;
    tactileFeedback.playTap('light');
    setLocalBusyId(pulseId);
    try {
      await onDismissPulse(pulseId);
    } finally {
      setLocalBusyId(null);
    }
  };

  const ctaClassName =
    visual.ctaTone === 'amber'
      ? 'pulse-strip__cta pulse-strip__cta--amber'
      : visual.ctaTone === 'emerald'
        ? 'pulse-strip__cta pulse-strip__cta--emerald'
        : 'pulse-strip__cta';

  return (
    <section
      id="proactive-pulse-strip"
      className={`pulse-strip pulse-strip--${visual.stripTone}`}
      aria-label="Suggestion proactive"
      aria-live="polite"
    >
      <div className="pulse-strip__top">
        <div className="pulse-strip__meta">
          <span
            className={`pulse-strip__dot pulse-strip__dot--${visual.dotTone}`}
            aria-hidden="true"
          />
          <span className="pulse-strip__source">
            {visual.icon}
            <span>{visual.label}</span>
          </span>
          {activePulse.status === 'awaiting_permission' && (
            <span className="pulse-strip__status-pill">Validation requise</span>
          )}
        </div>

        <div className="pulse-strip__controls">
          {hasMultiple && (
            <div className="pulse-strip__pager" aria-label="Navigation des suggestions">
              <button
                type="button"
                id="btn-pulse-prev"
                className="pulse-strip__pager-btn"
                onClick={handlePrev}
                aria-label="Suggestion précédente"
              >
                <ChevronLeft size={13} />
              </button>
              <span className="pulse-strip__pager-count">
                {safeIndex + 1}/{visiblePulses.length}
              </span>
              <button
                type="button"
                id="btn-pulse-next"
                className="pulse-strip__pager-btn"
                onClick={handleNext}
                aria-label="Suggestion suivante"
              >
                <ChevronRight size={13} />
              </button>
            </div>
          )}

          {onOpenAutonomy && (
            <button
              type="button"
              id="btn-pulse-open-autonomy"
              className="pulse-strip__icon-btn"
              onClick={() => {
                tactileFeedback.playTap('light');
                onOpenAutonomy();
              }}
              aria-label="Réglages d'autonomie IA"
              title="Autonomie & autorisations"
            >
              <Shield size={13} />
            </button>
          )}

          <button
            type="button"
            id="btn-pulse-dismiss"
            className="pulse-strip__icon-btn"
            onClick={() => void handleDismiss()}
            disabled={isBusy}
            aria-label="Ignorer cette suggestion"
            title="Ignorer"
          >
            <X size={13} />
          </button>
        </div>
      </div>

      <div className="pulse-strip__copy">
        <div className="pulse-strip__title">{activePulse.title}</div>
        <div className="pulse-strip__reason">
          {activePulse.reasoning || activePulse.summary}
        </div>
      </div>

      <div className="pulse-strip__actions">
        <button
          type="button"
          id="btn-pulse-act"
          className={ctaClassName}
          disabled={isBusy}
          onClick={() => void handleAct()}
        >
          {isBusy ? (
            <Loader2 size={13} className="hub-spin" />
          ) : (
            <ArrowRight size={13} />
          )}
          <span>{activePulse.suggested_action_label}</span>
        </button>

        <button
          type="button"
          id="btn-pulse-snooze"
          className="pulse-strip__snooze"
          disabled={isBusy}
          onClick={() => void handleSnooze()}
        >
          <Clock size={12} />
          <span>Plus tard</span>
        </button>
      </div>
    </section>
  );
};

export default ProactivePulseStrip;
