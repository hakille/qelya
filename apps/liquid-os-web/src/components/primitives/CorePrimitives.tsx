import React, { useState } from 'react';
import { AlertTriangle, Check, CheckCircle2, Info, Lock, SlidersHorizontal, Snowflake } from 'lucide-react';
import { formatMinorCurrency } from '../../lib/format';
import {
  normalizeEventStatus,
  normalizeSubscriptionStatus,
  normalizeTone,
  type ActionChipRow,
  type AlertBanner,
  type FilteredList,
  type HeaderStat,
  type OptionSelector,
  type ProgressSkeleton,
  type ProjectMicroAction,
  type SubscriptionGuard,
  type TimeSlotPicker,
  type TimelineStream,
} from '../../lib/types';

export const HeaderStatView: React.FC<{ data: HeaderStat }> = ({ data }) => {
  const tone = normalizeTone(data.tone);
  return (
    <div className="prim-header-stat" id="primitive-header-stat">
      <div>
        <div className="prim-header-stat-label">{data.title}</div>
        <div className="prim-header-stat-val tabular-nums">
          <span>{data.value}</span>
          {data.unit && <span className="prim-header-stat-unit">{data.unit}</span>}
        </div>
      </div>
      {data.delta_badge && (
        <span className={`badge badge--${tone} tabular-nums`}>{data.delta_badge}</span>
      )}
    </div>
  );
};

export const OptionSelectorView: React.FC<{
  data: OptionSelector;
  onSelectOption?: (optionId: string, priceMinor?: number | null, title?: string) => void;
}> = ({ data, onSelectOption }) => {
  const [selectedId, setSelectedId] = useState<string | null | undefined>(data.selected_id);

  const handleSelect = (optId: string, priceMinor?: number | null, title?: string) => {
    setSelectedId(optId);
    onSelectOption?.(optId, priceMinor, title);
  };

  return (
    <div className="prim-options" id="primitive-option-selector">
      <div className="prim-prompt">{data.prompt}</div>
      {data.options.map((opt) => {
        const active = selectedId === opt.id;
        return (
          <button
            key={opt.id}
            type="button"
            id={`option-${opt.id}`}
            className={`prim-option-btn ${active ? 'prim-option-btn--selected' : ''}`}
            onClick={() => handleSelect(opt.id, opt.price_minor, opt.title)}
          >
            <div style={{ minWidth: 0 }}>
              <div className="prim-option-title" style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                <span>{opt.title}</span>
                {active && <Check size={13} color="#3B82F6" strokeWidth={2.8} />}
              </div>
              {opt.subtitle && <div className="prim-option-sub">{opt.subtitle}</div>}
            </div>
            <div className="prim-option-right">
              {typeof opt.price_minor === 'number' && (
                <span className="tabular-nums" style={{ fontSize: 13.5, fontWeight: 700 }}>
                  {formatMinorCurrency(opt.price_minor, opt.currency ?? 'EUR')}
                </span>
              )}
              <div style={{ display: 'flex', gap: 4 }}>
                {opt.badge && <span className="badge badge--action">{opt.badge}</span>}
                {opt.metric && <span className="badge badge--finance">{opt.metric}</span>}
              </div>
            </div>
          </button>
        );
      })}
    </div>
  );
};

export const TimeSlotPickerView: React.FC<{ data: TimeSlotPicker }> = ({ data }) => {
  const [selected, setSelected] = useState<string | null | undefined>(data.selected_slot_id);
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }} id="primitive-timeslot-picker">
      <div className="prim-prompt">{data.date_label}</div>
      <div className="prim-slots-grid">
        {data.slots.map((slot) => {
          const isSelected = selected === slot.id;
          return (
            <button
              key={slot.id}
              type="button"
              id={`slot-${slot.id}`}
              className={`prim-slot-btn ${isSelected ? 'prim-slot-btn--selected' : ''} ${
                slot.conflict ? 'prim-slot-btn--conflict' : ''
              }`}
              onClick={() => setSelected(slot.id)}
            >
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', width: '100%' }}>
                <span className="tabular-nums" style={{ fontSize: 14, fontWeight: 600 }}>
                  {slot.time_label}
                </span>
                {slot.recommended && <span className="badge badge--finance">Optimal</span>}
                {slot.conflict && <span className="badge badge--alert">Serré</span>}
              </div>
              {slot.margin_label && (
                <span className="tabular-nums" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
                  {slot.margin_label}
                </span>
              )}
            </button>
          );
        })}
      </div>
    </div>
  );
};

export const SubscriptionGuardView: React.FC<{
  data: SubscriptionGuard;
  onControlSubscription?: (subId: string, status: 'active' | 'frozen' | 'capped', limitMinor?: number) => Promise<void>;
}> = ({ data, onControlSubscription }) => {
  const [status, setStatus] = useState(normalizeSubscriptionStatus(data.status));
  const [busy, setBusy] = useState(false);

  const change = async (next: 'active' | 'frozen' | 'capped', limitMinor?: number) => {
    setBusy(true);
    try {
      await onControlSubscription?.(data.subscription_id, next, limitMinor);
      setStatus(next === 'capped' ? { type: 'capped', limit_minor: limitMinor ?? data.amount_minor } : { type: next });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className={`sub-row ${
        status.type === 'frozen' ? 'sub-row--frozen' : status.type === 'capped' ? 'sub-row--capped' : ''
      }`}
      id={`primitive-sub-guard-${data.subscription_id}`}
    >
      <div className="sub-row-top">
        <div>
          <div className="sub-name">{data.merchant_name}</div>
          <div className="sub-meta">
            {data.category} • <span className="mono">•••• {data.virtual_card_last4}</span> • Renouvellement {data.renewal_date}
          </div>
        </div>
        <div style={{ textAlign: 'right' }}>
          <div className="sub-price tabular-nums">{formatMinorCurrency(data.amount_minor, data.currency)}</div>
          {status.type === 'frozen' && (
            <span className="badge badge--neutral">
              <Snowflake size={10} /> Gelé
            </span>
          )}
          {status.type === 'capped' && (
            <span className="badge badge--alert tabular-nums">
              <SlidersHorizontal size={10} /> Max {formatMinorCurrency(status.limit_minor ?? data.amount_minor, data.currency)}
            </span>
          )}
          {status.type === 'active' && <span className="badge badge--finance">Actif</span>}
        </div>
      </div>

      <div className="sub-controls">
        <div className="segmented-control">
          <button
            type="button"
            disabled={busy}
            className={`seg-btn ${status.type === 'active' ? 'seg-btn--active' : ''}`}
            onClick={() => change('active')}
          >
            Actif
          </button>
          <button
            type="button"
            disabled={busy}
            className={`seg-btn ${status.type === 'capped' ? 'seg-btn--capped' : ''}`}
            onClick={() => change('capped', status.limit_minor ?? 2000)}
          >
            Plafonner
          </button>
          <button
            type="button"
            disabled={busy}
            className={`seg-btn ${status.type === 'frozen' ? 'seg-btn--frozen' : ''}`}
            onClick={() => change('frozen')}
          >
            Geler
          </button>
        </div>
        <span style={{ fontSize: 10.5, color: 'var(--text-muted)', display: 'inline-flex', alignItems: 'center', gap: 4 }}>
          <Lock size={11} /> Carte protégée
        </span>
      </div>
    </div>
  );
};

export const TimelineStreamView: React.FC<{ data: TimelineStream }> = ({ data }) => (
  <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }} id="primitive-timeline-stream">
    {data.delay_alert && (
      <div className="delay-alert-box">
        <div className="delay-alert-head">
          <AlertTriangle size={13} />
          <span>{data.delay_alert}</span>
        </div>
      </div>
    )}
    {data.events.map((ev) => {
      const st = normalizeEventStatus(ev.status);
      return (
        <div key={ev.id} className={`timeline-item ${st === 'delayed' ? 'timeline-item--delayed' : ''}`}>
          <span className="timeline-time tabular-nums">{ev.time_label}</span>
          <div>
            <div className="timeline-event-title">{ev.title}</div>
            {ev.location && <div className="timeline-event-loc">{ev.location}</div>}
          </div>
        </div>
      );
    })}
  </div>
);

export const ProjectMicroActionView: React.FC<{
  data: ProjectMicroAction;
  onToggleProject?: (projectId: string) => Promise<void>;
}> = ({ data, onToggleProject }) => {
  const [completed, setCompleted] = useState(data.completed);
  const toggle = async () => {
    setCompleted((v) => !v);
    await onToggleProject?.(data.project_id);
  };
  return (
    <div className={`project-card ${completed ? 'project-card--done' : ''}`} id={`primitive-project-${data.project_id}`}>
      <div className="project-top">
        <div className="project-title">{data.title}</div>
        <span className="badge badge--action tabular-nums">{completed ? 100 : data.progress_pct}%</span>
      </div>
      <div className="project-progress-track">
        <div className="project-progress-fill" style={{ width: `${completed ? 100 : data.progress_pct}%` }} />
      </div>
      <button type="button" className="project-action-btn" onClick={toggle}>
        <span className="project-check">
          <Check size={13} strokeWidth={3} />
        </span>
        <span className="project-action-text">{data.next_action}</span>
      </button>
    </div>
  );
};

function isDietaryOrFoodList(data: FilteredList): boolean {
  const headerAndTags = [data.heading, ...data.filter_tags].join(' ').toLowerCase();
  if (
    /(email|e-mail|mail|boîte|boite|inbox|message|alerte|notification|pull request|github|playlist|spotify|vol|flight)/i.test(
      headerAndTags
    )
  ) {
    return false;
  }
  return /(menu|plat|végétarien|vegetarien|végan|vegan|allergène|allergene|sans gluten|gluten|arachide|restaurant|resto|carte des plats|gastronomie|cuisine|repas|ramen|sushi|bistro)/i.test(
    headerAndTags
  );
}

export const FilteredListView: React.FC<{ data: FilteredList }> = ({ data }) => {
  const [activeTag, setActiveTag] = useState<string | null>(null);
  const [compatibleOnly, setCompatibleOnly] = useState(false);

  const isFoodList = isDietaryOrFoodList(data);
  const compatibleCount = data.items.filter((i) => i.compatible).length;
  const hasIncompatible = compatibleCount < data.items.length;

  const visibleItems = data.items.filter((item) => {
    if (isFoodList && compatibleOnly && !item.compatible) return false;
    if (activeTag) {
      return item.tags.some((t) => t.toLowerCase() === activeTag.toLowerCase());
    }
    return true;
  });

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 9 }} id="primitive-filtered-list">
      {/* Header with contextual dietary switch (food/menu lists only) */}
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 10,
          flexWrap: 'wrap',
        }}
      >
        <div className="prim-prompt" style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
          <span>{data.heading}</span>
          <span className="tabular-nums" style={{ fontSize: 10.5, color: 'var(--text-muted)', fontWeight: 500 }}>
            {isFoodList ? `(${compatibleCount}/${data.items.length})` : `(${visibleItems.length})`}
          </span>
        </div>

        {isFoodList && hasIncompatible && (
          <button
            type="button"
            id="btn-toggle-compatible-only"
            role="switch"
            aria-checked={compatibleOnly}
            onClick={() => setCompatibleOnly((v) => !v)}
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              gap: 7,
              padding: '3px 8px 3px 9px',
              borderRadius: 999,
              background: compatibleOnly ? 'rgba(16, 185, 129, 0.14)' : 'var(--bg-surface-subtle)',
              border: `1px solid ${compatibleOnly ? 'rgba(16, 185, 129, 0.45)' : 'var(--border-crisp)'}`,
              color: compatibleOnly ? '#10B981' : 'var(--text-secondary)',
              fontSize: 11,
              fontWeight: 600,
              transition: 'all 160ms ease',
            }}
          >
            <span>Compatibles uniquement</span>
            <span
              aria-hidden="true"
              style={{
                width: 28,
                height: 16,
                borderRadius: 999,
                background: compatibleOnly ? '#10B981' : '#26324D',
                padding: 2,
                display: 'inline-flex',
                alignItems: 'center',
                justifyContent: compatibleOnly ? 'flex-end' : 'flex-start',
                transition: 'background 160ms ease',
              }}
            >
              <span
                style={{
                  width: 12,
                  height: 12,
                  borderRadius: '50%',
                  background: '#F8FAFC',
                  boxShadow: '0 1px 2px rgba(0,0,0,0.4)',
                }}
              />
            </span>
          </button>
        )}
      </div>

      {data.filter_tags.length > 0 && (
        <div className="prim-filter-pills">
          <button
            type="button"
            className={`filter-pill ${activeTag === null ? 'filter-pill--active' : ''}`}
            onClick={() => setActiveTag(null)}
          >
            Tous
          </button>
          {data.filter_tags.map((tag) => (
            <button
              key={tag}
              type="button"
              className={`filter-pill ${activeTag === tag ? 'filter-pill--active' : ''}`}
              onClick={() => setActiveTag(activeTag === tag ? null : tag)}
            >
              {tag}
            </button>
          ))}
        </div>
      )}

      <div style={{ display: 'flex', flexDirection: 'column', gap: 7 }}>
        {visibleItems.map((item) => (
          <div
            key={item.id}
            className={`filtered-item-row ${isFoodList && !item.compatible ? 'filtered-item-row--incompat' : ''}`}
          >
            <div style={{ minWidth: 0 }}>
              <div style={{ fontSize: 13, fontWeight: 600, color: 'var(--text-primary)' }}>{item.title}</div>
              {item.subtitle && (
                <div style={{ fontSize: 11, color: 'var(--text-secondary)', marginTop: 2 }}>{item.subtitle}</div>
              )}
            </div>
            <div style={{ textAlign: 'right', flexShrink: 0 }}>
              {item.price_label && (
                <div className="tabular-nums" style={{ fontSize: 12.5, fontWeight: 600 }}>
                  {item.price_label}
                </div>
              )}
              {isFoodList ? (
                <span className={`badge ${item.compatible ? 'badge--finance' : 'badge--neutral'}`}>
                  {item.compatible ? 'Compatible' : 'À éviter'}
                </span>
              ) : (
                <span className={`badge ${item.compatible ? 'badge--action' : 'badge--neutral'}`}>
                  {item.compatible ? 'Prioritaire' : 'Info'}
                </span>
              )}
            </div>
          </div>
        ))}

        {visibleItems.length === 0 && (
          <div
            style={{
              padding: '14px 12px',
              borderRadius: 12,
              background: 'var(--bg-surface-subtle)',
              border: '1px solid var(--border-subtle)',
              fontSize: 12,
              color: 'var(--text-secondary)',
              textAlign: 'center',
            }}
          >
            {isFoodList
              ? 'Aucun plat ne correspond à ces filtres.'
              : 'Aucun élément ne correspond à ce filtre.'}
          </div>
        )}
      </div>
    </div>
  );
};

export const AlertBannerView: React.FC<{
  data: AlertBanner;
  onRunIntent?: (cmd: string) => void;
}> = ({ data, onRunIntent }) => {
  const tone = normalizeTone(data.tone);
  const Icon = tone === 'alert' ? AlertTriangle : tone === 'finance' ? CheckCircle2 : Info;
  const iconColor =
    tone === 'alert' ? '#F59E0B' : tone === 'finance' ? '#10B981' : tone === 'action' ? '#3B82F6' : '#94A3B8';

  return (
    <div className={`prim-alert prim-alert--${tone}`} id="primitive-alert-banner">
      <div style={{ display: 'flex', alignItems: 'center', gap: 7, fontSize: 12.5, fontWeight: 600, color: iconColor }}>
        <Icon size={14} />
        <span>{data.title}</span>
      </div>
      <div style={{ fontSize: 12, color: 'var(--text-primary)', lineHeight: 1.42 }}>{data.message}</div>
      {data.action_label && data.action_intent && onRunIntent && (
        <div>
          <button
            type="button"
            className="micro-btn"
            onClick={() => onRunIntent(data.action_intent!)}
          >
            {data.action_label}
          </button>
        </div>
      )}
    </div>
  );
};

export const ProgressSkeletonView: React.FC<{ data: ProgressSkeleton }> = ({ data }) => {
  const lower = data.stage_label.toLowerCase();
  const cleanLabel =
    lower.includes('primitive') || lower.includes('lcbp') || lower.includes('compilation')
      ? 'Analyse de la scène en cours…'
      : data.stage_label;

  return (
    <div
      className="prim-skeleton"
      id="primitive-progress-skeleton"
      role="progressbar"
      aria-valuenow={data.progress_pct}
    >
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', fontSize: 12 }}>
        <span style={{ fontWeight: 600, color: 'var(--text-primary)' }}>{cleanLabel}</span>
        <span className="tabular-nums" style={{ color: 'var(--accent-action)', fontWeight: 600 }}>
          {data.progress_pct}%
        </span>
      </div>
      <div className="skeleton-track">
        <div className="skeleton-fill" style={{ width: `${Math.min(100, Math.max(8, data.progress_pct))}%` }} />
      </div>
    </div>
  );
};

export const ActionChipRowView: React.FC<{
  data: ActionChipRow;
  onRunIntent?: (cmd: string) => void;
}> = ({ data, onRunIntent }) => (
  <div className="prim-chip-row" id="primitive-action-chips">
    {data.chips.map((chip) => (
      <button
        key={chip.id}
        type="button"
        id={`chip-${chip.id}`}
        className="prim-action-chip"
        onClick={() => onRunIntent?.(chip.intent_command)}
      >
        {chip.label}
      </button>
    ))}
  </div>
);
