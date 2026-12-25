import React, { useMemo, useRef, useState } from 'react';
import {
  ArrowDownLeft,
  ArrowUpRight,
  Check,
  ChevronRight,
  Cloud,
  Coffee,
  Copy,
  Eye,
  EyeOff,
  Lock,
  Nfc,
  ShieldCheck,
  ShoppingBag,
  SlidersHorizontal,
  Snowflake,
  Sparkles,
  Split,
  TrainFront,
  Utensils,
  X,
} from 'lucide-react';
import { formatMinorCurrency } from '../../lib/format';
import { tactileFeedback } from '../../lib/haptics';
import { computeSpendingAnalyticsFromVault } from '../../lib/offlineFallback';
import {
  normalizeSubscriptionStatus,
  type RecentTransaction,
  type SingleUseVirtualCard,
  type SpendingAnalyticsResponse,
  type SubscriptionItem,
  type VaultPayData,
} from '../../lib/types';
import { QelyaMark } from '../common/QelyaMark';
import { QuickPaySheet, type QuickPayMode } from './QuickPaySheet';
import { ReceiptSheet } from './ReceiptSheet';
import { SpendingAnalyticsWidget } from './SpendingAnalyticsWidget';

export interface VaultPayCardProps {
  data: VaultPayData;
  spendingAnalytics?: SpendingAnalyticsResponse | null;
  onControlSubscription: (
    subId: string,
    status: 'active' | 'frozen' | 'capped',
    limitMinor?: number
  ) => Promise<void> | void;
  onOpenQuickPay?: () => void;
  onTriggerIntent?: (command: string) => void;
  onQuickPayP2P?: (recipient: string, amountMinor: number, memo?: string) => void;
  onCreateVirtualCard?: (
    merchant: string,
    amountMinor: number,
    currency: string
  ) => Promise<SingleUseVirtualCard | null>;
  onSplitTransaction?: (tx: RecentTransaction) => void;
  onNotifyToast?: (message: string) => void;
}

const DEMO_FULL_PAN = '4532 8910 3412 4821';
const DEMO_MASKED_PAN = '4532 •••• •••• 4821';
const DEMO_CVV = '842';
const DEMO_EXPIRY = '09/28';

function renderBrandMonogram(merchantName: string, category: string): React.ReactNode {
  const lower = `${merchantName} ${category}`.toLowerCase();

  if (lower.includes('netflix')) {
    return (
      <span
        className="sub-brand-badge"
        style={{
          width: 36,
          height: 36,
          borderRadius: 11,
          background: 'rgba(239, 68, 68, 0.14)',
          border: '1px solid rgba(239, 68, 68, 0.3)',
          color: '#F87171',
          display: 'inline-flex',
          alignItems: 'center',
          justifyContent: 'center',
          flexShrink: 0,
        }}
        aria-hidden="true"
      >
        <svg width="15" height="16" viewBox="0 0 16 18" fill="none">
          <path d="M2.5 1.5H5.4L10.6 12.6V1.5H13.5V16.5H10.6L5.4 5.4V16.5H2.5V1.5Z" fill="currentColor" />
        </svg>
      </span>
    );
  }

  if (lower.includes('spotify')) {
    return (
      <span
        className="sub-brand-badge"
        style={{
          width: 36,
          height: 36,
          borderRadius: 11,
          background: 'rgba(16, 185, 129, 0.14)',
          border: '1px solid rgba(16, 185, 129, 0.32)',
          color: '#34D399',
          display: 'inline-flex',
          alignItems: 'center',
          justifyContent: 'center',
          flexShrink: 0,
        }}
        aria-hidden="true"
      >
        <svg width="17" height="17" viewBox="0 0 20 20" fill="none">
          <path
            d="M4.2 7.2C7.8 6.1 12.6 6.4 15.9 8.2"
            stroke="currentColor"
            strokeWidth="1.9"
            strokeLinecap="round"
          />
          <path
            d="M5.2 10.6C8.1 9.8 11.9 10.1 14.6 11.5"
            stroke="currentColor"
            strokeWidth="1.7"
            strokeLinecap="round"
          />
          <path
            d="M6.4 13.8C8.6 13.2 11.3 13.5 13.3 14.5"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinecap="round"
          />
        </svg>
      </span>
    );
  }

  if (lower.includes('adobe')) {
    return (
      <span
        className="sub-brand-badge"
        style={{
          width: 36,
          height: 36,
          borderRadius: 11,
          background: 'rgba(245, 158, 11, 0.14)',
          border: '1px solid rgba(245, 158, 11, 0.32)',
          color: '#FBBF24',
          display: 'inline-flex',
          alignItems: 'center',
          justifyContent: 'center',
          flexShrink: 0,
        }}
        aria-hidden="true"
      >
        <svg width="16" height="16" viewBox="0 0 18 18" fill="none">
          <path
            d="M9 2.5L15.5 15.5H12.2L10.7 12.2H7.3L5.8 15.5H2.5L9 2.5ZM9 6.6L8 9.7H10L9 6.6Z"
            fill="currentColor"
          />
        </svg>
      </span>
    );
  }

  if (lower.includes('basic-fit') || lower.includes('basic fit') || lower.includes('sport')) {
    return (
      <span
        className="sub-brand-badge"
        style={{
          width: 36,
          height: 36,
          borderRadius: 11,
          background: 'rgba(245, 158, 11, 0.14)',
          border: '1px solid rgba(245, 158, 11, 0.32)',
          color: '#F59E0B',
          display: 'inline-flex',
          alignItems: 'center',
          justifyContent: 'center',
          fontSize: 15,
          fontWeight: 800,
          letterSpacing: '-0.03em',
          flexShrink: 0,
        }}
        aria-hidden="true"
      >
        B
      </span>
    );
  }

  if (lower.includes('icloud') || lower.includes('cloud') || lower.includes('stockage')) {
    return (
      <span
        className="sub-brand-badge"
        style={{
          width: 36,
          height: 36,
          borderRadius: 11,
          background: 'rgba(59, 130, 246, 0.15)',
          border: '1px solid rgba(59, 130, 246, 0.34)',
          color: '#60A5FA',
          display: 'inline-flex',
          alignItems: 'center',
          justifyContent: 'center',
          flexShrink: 0,
        }}
        aria-hidden="true"
      >
        <Cloud size={17} />
      </span>
    );
  }

  if (lower.includes('navigo') || lower.includes('mobilité') || lower.includes('transport')) {
    return (
      <span
        className="sub-brand-badge"
        style={{
          width: 36,
          height: 36,
          borderRadius: 11,
          background: 'rgba(59, 130, 246, 0.14)',
          border: '1px solid rgba(59, 130, 246, 0.3)',
          color: '#60A5FA',
          display: 'inline-flex',
          alignItems: 'center',
          justifyContent: 'center',
          flexShrink: 0,
        }}
        aria-hidden="true"
      >
        <TrainFront size={16} />
      </span>
    );
  }

  const initial = merchantName.trim().charAt(0).toUpperCase() || 'L';
  return (
    <span
      className="sub-brand-badge"
      style={{
        width: 36,
        height: 36,
        borderRadius: 11,
        background: 'rgba(148, 163, 184, 0.14)',
        border: '1px solid rgba(148, 163, 184, 0.28)',
        color: '#E2E8F0',
        display: 'inline-flex',
        alignItems: 'center',
        justifyContent: 'center',
        fontSize: 14,
        fontWeight: 700,
        flexShrink: 0,
      }}
      aria-hidden="true"
    >
      {initial}
    </span>
  );
}

function renderTxIcon(tx: RecentTransaction): React.ReactNode {
  const lower = `${tx.category} ${tx.merchant_name}`.toLowerCase();
  if (lower.includes('café') || lower.includes('cafe') || lower.includes('kitsuné')) {
    return <Coffee size={15} color="#FBBF24" />;
  }
  if (lower.includes('boulangerie') || lower.includes('bistro') || lower.includes('resto') || lower.includes('miznon')) {
    return <Utensils size={15} color="#34D399" />;
  }
  return <ShoppingBag size={15} color="#60A5FA" />;
}

const TX_CATEGORY_LABELS: Record<string, string> = {
  dining: 'Restauration',
  restaurant: 'Restauration',
  food: 'Restauration',
  cafe: 'Café',
  coffee: 'Café',
  transport: 'Transports',
  transit: 'Transports',
  mobility: 'Transports',
  subscription: 'Abonnement',
  subscriptions: 'Abonnement',
  retail: 'Boutique',
  shopping: 'Boutique',
  transfer: 'Transfert',
  p2p: 'Transfert',
  groceries: 'Courses',
  travel: 'Voyage',
  entertainment: 'Loisirs',
  health: 'Santé',
};

function formatTxCategory(rawCategory: string): string {
  const clean = (rawCategory ?? '').trim();
  if (!clean) return 'Paiement';
  const mapped = TX_CATEGORY_LABELS[clean.toLowerCase()];
  if (mapped) return mapped;
  return clean.charAt(0).toUpperCase() + clean.slice(1);
}

const FR_TX_DATE_FORMATTER = new Intl.DateTimeFormat('fr-FR', {
  day: 'numeric',
  month: 'short',
  timeZone: 'UTC',
});

const FR_TX_TIME_FORMATTER = new Intl.DateTimeFormat('fr-FR', {
  hour: '2-digit',
  minute: '2-digit',
  hour12: false,
  timeZone: 'UTC',
});

function formatTxTimestamp(rawTimestamp: string): string {
  const clean = (rawTimestamp ?? '').trim();
  if (!clean) return '';
  if (/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}/.test(clean)) {
    const parsed = new Date(clean);
    if (!Number.isNaN(parsed.getTime())) {
      const datePart = FR_TX_DATE_FORMATTER.format(parsed);
      const timePart = FR_TX_TIME_FORMATTER.format(parsed);
      return `${datePart} • ${timePart}`;
    }
  }
  return clean;
}

export const VaultPayCard: React.FC<VaultPayCardProps> = ({
  data,
  spendingAnalytics,
  onControlSubscription,
  onOpenQuickPay,
  onTriggerIntent,
  onQuickPayP2P,
  onCreateVirtualCard,
  onSplitTransaction,
  onNotifyToast,
}) => {
  const [busySubId, setBusySubId] = useState<string | null>(null);
  const [expandedCapSubId, setExpandedCapSubId] = useState<string | null>(null);
  const [capDraftEuros, setCapDraftEuros] = useState<Record<string, number>>({});

  // 3D Virtual Card interactive state
  const cardRef = useRef<HTMLDivElement | null>(null);
  const [tilt, setTilt] = useState<{ rx: number; ry: number; px: number; py: number; hovering: boolean }>({
    rx: 0,
    ry: 0,
    px: 50,
    py: 50,
    hovering: false,
  });
  const [cardRevealed, setCardRevealed] = useState(false);
  const [copiedField, setCopiedField] = useState<'pan' | 'cvv' | null>(null);

  // Live 7-day spending analytics: blends live gateway snapshot with immediate local recalculation
  // when subscriptions are frozen/capped or new transactions arrive.
  const liveAnalytics = useMemo(() => {
    const computed = computeSpendingAnalyticsFromVault(data);
    if (
      spendingAnalytics &&
      spendingAnalytics.daily_series?.length > 0 &&
      spendingAnalytics.remaining_to_live_minor === data.remaining_to_live_minor &&
      spendingAnalytics.active_subscriptions_monthly_minor ===
        computed.active_subscriptions_monthly_minor
    ) {
      return spendingAnalytics;
    }
    return computed;
  }, [data, spendingAnalytics]);

  // Inline Single-Use Ephemeral Card state
  const [creatingEphemeral, setCreatingEphemeral] = useState(false);
  const [ephemeralCard, setEphemeralCard] = useState<SingleUseVirtualCard | null>(null);
  const [copiedEphemeral, setCopiedEphemeral] = useState(false);

  // Sheets state
  const [quickPayState, setQuickPayState] = useState<{ open: boolean; mode: QuickPayMode }>({
    open: false,
    mode: 'send',
  });
  const [selectedReceipt, setSelectedReceipt] = useState<RecentTransaction | null>(null);

  // Budget pace arc math (210-degree sleek OLED gauge)
  const arcMetrics = useMemo(() => {
    const totalBase = Math.max(data.checking_minor, data.remaining_to_live_minor + data.vault_reserved_minor, 1);
    const ratio = Math.max(0.08, Math.min(0.96, data.remaining_to_live_minor / totalBase));
    const radius = 88;
    const arcSweepDeg = 210;
    const circumference = 2 * Math.PI * radius;
    const arcLength = (arcSweepDeg / 360) * circumference;
    const filledLength = arcLength * ratio;
    const isTight = data.remaining_to_live_minor < 30000;
    return {
      ratio,
      radius,
      circumference,
      arcLength,
      filledLength,
      isTight,
      paceLabel: isTight
        ? 'Rythme à surveiller • 6 jours restants'
        : 'Rythme maîtrisé • 6 jours restants',
    };
  }, [data.checking_minor, data.remaining_to_live_minor, data.vault_reserved_minor]);

  const handleCardPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const el = cardRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    const nx = Math.max(-1, Math.min(1, ((e.clientX - rect.left) / rect.width) * 2 - 1));
    const ny = Math.max(-1, Math.min(1, ((e.clientY - rect.top) / rect.height) * 2 - 1));
    const ry = Number((nx * 6.5).toFixed(2));
    const rx = Number((-ny * 6.5).toFixed(2));
    const px = Math.round(((e.clientX - rect.left) / rect.width) * 100);
    const py = Math.round(((e.clientY - rect.top) / rect.height) * 100);
    setTilt({ rx, ry, px, py, hovering: true });
  };

  const handleCardPointerLeave = () => {
    setTilt({ rx: 0, ry: 0, px: 50, py: 50, hovering: false });
  };

  const handleToggleCardReveal = () => {
    tactileFeedback.playTap('light');
    setCardRevealed((prev) => !prev);
  };

  const handleCopyCardField = (e: React.MouseEvent, field: 'pan' | 'cvv') => {
    e.stopPropagation();
    tactileFeedback.playSuccessPop();
    const text = field === 'pan' ? DEMO_FULL_PAN : DEMO_CVV;
    void navigator.clipboard?.writeText(text).catch(() => {});
    setCopiedField(field);
    onNotifyToast?.(field === 'pan' ? 'Numéro de carte copié' : 'Code CVV copié');
    window.setTimeout(() => {
      setCopiedField((prev) => (prev === field ? null : prev));
    }, 1800);
  };

  const handleOpenQuickPayMode = (mode: QuickPayMode) => {
    tactileFeedback.playTap('light');
    if (onQuickPayP2P || onTriggerIntent) {
      setQuickPayState({ open: true, mode });
    } else if (onOpenQuickPay) {
      onOpenQuickPay();
    } else {
      setQuickPayState({ open: true, mode });
    }
  };

  const handleGenerateEphemeralCard = async () => {
    if (creatingEphemeral) return;
    tactileFeedback.playTap('medium');
    setCreatingEphemeral(true);
    try {
      let generated: SingleUseVirtualCard | null = null;
      if (onCreateVirtualCard) {
        generated = await onCreateVirtualCard('Achat en ligne', 4900, data.currency);
      }
      if (!generated) {
        const suffix = String(Math.floor(1000 + Math.random() * 9000));
        const cvv = String(Math.floor(100 + Math.random() * 900));
        generated = {
          card_id: `vc-${Date.now()}`,
          merchant_name: 'Achat en ligne sécurisé',
          masked_pan: `4532 7419 8820 ${suffix}`,
          cvv,
          expiry: '03/27',
          exact_amount_minor: 4900,
          currency: data.currency,
          status: 'Active',
        };
      }
      tactileFeedback.playSuccessPop();
      setEphemeralCard(generated);
    } finally {
      setCreatingEphemeral(false);
    }
  };

  const handleCopyEphemeral = () => {
    if (!ephemeralCard) return;
    tactileFeedback.playSuccessPop();
    void navigator.clipboard
      ?.writeText(`${ephemeralCard.masked_pan} • Exp ${ephemeralCard.expiry} • CVV ${ephemeralCard.cvv}`)
      .catch(() => {});
    setCopiedEphemeral(true);
    window.setTimeout(() => setCopiedEphemeral(false), 1800);
  };

  const handleStatusChange = async (
    subId: string,
    status: 'active' | 'frozen' | 'capped',
    limitMinor?: number
  ) => {
    if (status === 'frozen') {
      tactileFeedback.playFreezeThud();
    } else {
      tactileFeedback.playSuccessPop();
    }
    setBusySubId(subId);
    try {
      await onControlSubscription(subId, status, limitMinor);
    } finally {
      setBusySubId(null);
    }
  };

  const toggleCapDrawer = (sub: SubscriptionItem) => {
    tactileFeedback.playTap('light');
    if (expandedCapSubId === sub.id) {
      setExpandedCapSubId(null);
      return;
    }
    const norm = normalizeSubscriptionStatus(sub.status);
    const currentEuros = Math.round((norm.limit_minor ?? Math.max(sub.amount_minor, 1500)) / 100);
    setCapDraftEuros((prev) => ({
      ...prev,
      [sub.id]: Math.max(5, currentEuros),
    }));
    setExpandedCapSubId(sub.id);
  };

  const activeSubsCount = useMemo(
    () =>
      data.subscriptions.filter((s) => normalizeSubscriptionStatus(s.status).type !== 'frozen').length,
    [data.subscriptions]
  );

  return (
    <article className="master-card" aria-label="Vault & Pay" id="master-card-vault">
      <div className="master-card-scroll">
        {/* Clean Consumer Header */}
        <div className="master-card-top">
          <div>
            <div className="master-card-kicker">Portefeuille • Paris</div>
            <h2 className="master-card-title">Vault &amp; Pay</h2>
          </div>
          <span className="badge badge--finance">
            <ShieldCheck size={12} />
            Compte protégé
          </span>
        </div>

        {/* Budget Pace Hero with Curved SVG Progress Arc */}
        <section
          className="vault-hero budget-hero"
          aria-label="Solde Reste-à-vivre"
          style={{
            position: 'relative',
            padding: '14px 14px 14px',
            borderRadius: 18,
            background: 'linear-gradient(180deg, rgba(22, 33, 56, 0.72) 0%, rgba(16, 23, 39, 0.96) 100%)',
            border: '1px solid var(--border-subtle)',
            display: 'flex',
            flexDirection: 'column',
            alignItems: 'center',
            gap: 10,
          }}
        >
          <div
            className="budget-arc-wrap"
            style={{
              position: 'relative',
              width: '100%',
              maxWidth: 256,
              height: 126,
              display: 'flex',
              flexDirection: 'column',
              alignItems: 'center',
              justifyContent: 'flex-end',
            }}
          >
            <svg
              viewBox="0 0 220 124"
              aria-hidden="true"
              style={{
                position: 'absolute',
                inset: 0,
                width: '100%',
                height: '100%',
                overflow: 'visible',
              }}
            >
              <defs>
                <linearGradient id="liquidBudgetArcGrad" x1="0%" y1="100%" x2="100%" y2="0%">
                  <stop offset="0%" stopColor="#3B82F6" />
                  <stop offset="100%" stopColor={arcMetrics.isTight ? '#F59E0B' : '#10B981'} />
                </linearGradient>
              </defs>
              {/* Background Arc Track */}
              <circle
                cx="110"
                cy="104"
                r={arcMetrics.radius}
                fill="none"
                stroke="rgba(51, 67, 102, 0.55)"
                strokeWidth="7"
                strokeLinecap="round"
                strokeDasharray={`${arcMetrics.arcLength} ${arcMetrics.circumference}`}
                transform="rotate(165 110 104)"
              />
              {/* Animated Progress Arc */}
              <circle
                cx="110"
                cy="104"
                r={arcMetrics.radius}
                fill="none"
                stroke="url(#liquidBudgetArcGrad)"
                strokeWidth="7"
                strokeLinecap="round"
                strokeDasharray={`${arcMetrics.filledLength} ${arcMetrics.circumference}`}
                transform="rotate(165 110 104)"
                style={{ transition: 'stroke-dasharray 540ms cubic-bezier(0.22, 1, 0.36, 1)' }}
              />
            </svg>

            <div style={{ position: 'relative', zIndex: 2, textAlign: 'center', paddingBottom: 4 }}>
              <div
                className="vault-balance-label"
                style={{ fontSize: 11.5, color: 'var(--text-secondary)', fontWeight: 500 }}
              >
                Reste-à-vivre
              </div>
              <div
                className="vault-balance-amount tabular-nums"
                id="vault-remaining-balance"
                style={{
                  fontSize: 31,
                  fontWeight: 700,
                  letterSpacing: '-0.035em',
                  color: 'var(--text-primary)',
                  lineHeight: 1.08,
                  marginTop: 3,
                }}
              >
                {formatMinorCurrency(data.remaining_to_live_minor, data.currency)}
              </div>
            </div>
          </div>

          {/* Consumer Pace Subtitle Pill */}
          <div
            className="budget-pace-pill"
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              gap: 6,
              padding: '4px 11px',
              borderRadius: 999,
              background: arcMetrics.isTight ? 'var(--accent-alert-soft)' : 'var(--accent-finance-soft)',
              border: `1px solid ${arcMetrics.isTight ? 'var(--accent-alert-border)' : 'var(--accent-finance-border)'}`,
              color: arcMetrics.isTight ? 'var(--accent-alert)' : '#34D399',
              fontSize: 11.5,
              fontWeight: 600,
            }}
          >
            <span
              style={{
                width: 6,
                height: 6,
                borderRadius: '50%',
                background: arcMetrics.isTight ? 'var(--accent-alert)' : 'var(--accent-finance)',
              }}
            />
            <span>{arcMetrics.paceLabel}</span>
          </div>

          {/* Compact Solde courant & Réservé abos pills */}
          <div
            className="vault-sub-metrics"
            style={{
              width: '100%',
              display: 'grid',
              gridTemplateColumns: 'repeat(2, minmax(0, 1fr))',
              gap: 8,
              paddingTop: 6,
              borderTop: '1px solid var(--border-subtle)',
            }}
          >
            <div
              className="vault-sub-metric"
              style={{
                padding: '8px 11px',
                borderRadius: 12,
                background: 'rgba(10, 15, 29, 0.52)',
                border: '1px solid rgba(38, 50, 77, 0.5)',
              }}
            >
              <span className="vault-sub-label">Solde courant</span>
              <span className="vault-sub-val tabular-nums" id="vault-checking-balance">
                {formatMinorCurrency(data.checking_minor, data.currency)}
              </span>
            </div>
            <div
              className="vault-sub-metric"
              style={{
                padding: '8px 11px',
                borderRadius: 12,
                background: 'rgba(10, 15, 29, 0.52)',
                border: '1px solid rgba(38, 50, 77, 0.5)',
              }}
            >
              <span className="vault-sub-label">Réservé abos</span>
              <span className="vault-sub-val tabular-nums" id="vault-reserved-balance">
                {formatMinorCurrency(data.vault_reserved_minor, data.currency)}
              </span>
            </div>
          </div>
        </section>

        {/* Interactive 3D-Tilting OLED Titanium Virtual Card */}
        <section aria-label="Carte Virtuelle Qelya" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <div
            ref={cardRef}
            id="vault-titanium-card"
            className="vault-metal-card"
            role="button"
            tabIndex={0}
            aria-label={cardRevealed ? 'Masquer les numéros de la carte' : 'Afficher les numéros de la carte'}
            onPointerMove={handleCardPointerMove}
            onPointerLeave={handleCardPointerLeave}
            onClick={handleToggleCardReveal}
            onKeyDown={(e) => {
              if (e.key === 'Enter' || e.key === ' ') {
                e.preventDefault();
                handleToggleCardReveal();
              }
            }}
            style={{
              position: 'relative',
              borderRadius: 19,
              padding: '16px 17px 14px',
              background:
                'linear-gradient(136deg, #25334C 0%, #151F33 44%, #0B1222 100%)',
              border: tilt.hovering
                ? '1px solid rgba(148, 163, 184, 0.42)'
                : '1px solid rgba(148, 163, 184, 0.25)',
              boxShadow: tilt.hovering
                ? '0 20px 42px rgba(2, 6, 18, 0.72), inset 0 1px 0 rgba(248, 250, 252, 0.22)'
                : '0 14px 34px rgba(2, 6, 18, 0.62), inset 0 1px 0 rgba(248, 250, 252, 0.14)',
              overflow: 'hidden',
              cursor: 'pointer',
              transform: `perspective(820px) rotateX(${tilt.rx}deg) rotateY(${tilt.ry}deg)`,
              transition: tilt.hovering
                ? 'transform 65ms linear, border-color 140ms ease, box-shadow 180ms ease'
                : 'transform 340ms cubic-bezier(0.22, 1, 0.36, 1), border-color 220ms ease, box-shadow 260ms ease',
              transformStyle: 'preserve-3d',
              display: 'flex',
              flexDirection: 'column',
              gap: 14,
            }}
          >
            {/* Dynamic Metallic Brushed Specular Highlight */}
            <div
              className="vault-metal-sheen"
              aria-hidden="true"
              style={{
                position: 'absolute',
                inset: 0,
                pointerEvents: 'none',
                background: `radial-gradient(circle 210px at ${tilt.px}% ${tilt.py}%, rgba(248, 250, 252, ${
                  tilt.hovering ? 0.18 : 0.07
                }), rgba(16, 185, 129, ${tilt.hovering ? 0.08 : 0.025}) 42%, transparent 72%)`,
                transition: tilt.hovering ? 'none' : 'opacity 260ms ease',
              }}
            />

            {/* Diagonal Titanium Hairline Glint */}
            <div
              aria-hidden="true"
              style={{
                position: 'absolute',
                inset: 0,
                pointerEvents: 'none',
                background: `linear-gradient(${115 + tilt.ry * 2}deg, transparent 36%, rgba(248, 250, 252, ${
                  tilt.hovering ? 0.09 : 0.035
                }) 50%, transparent 64%)`,
              }}
            />

            {/* Card Top Row: Qelya SVG Mark + Status + Contactless NFC Wave Emblem */}
            <div style={{ position: 'relative', zIndex: 1, display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <span
                  style={{
                    width: 26,
                    height: 26,
                    borderRadius: 8,
                    background: 'rgba(10, 15, 29, 0.72)',
                    border: '1px solid rgba(148, 163, 184, 0.28)',
                    display: 'inline-flex',
                    alignItems: 'center',
                    justifyContent: 'center',
                    boxShadow: 'inset 0 1px 0 rgba(248, 250, 252, 0.12)',
                  }}
                >
                  <QelyaMark size={18} />
                </span>
                <div style={{ display: 'flex', flexDirection: 'column', lineHeight: 1.15 }}>
                  <span
                    style={{
                      fontSize: 12.5,
                      fontWeight: 680,
                      letterSpacing: '-0.01em',
                      color: '#F8FAFC',
                    }}
                  >
                    Qelya Titanium
                  </span>
                  <span style={{ fontSize: 10, color: '#94A3B8', fontWeight: 500 }}>
                    Carte Virtuelle
                  </span>
                </div>
              </div>

              <div style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                <span
                  style={{
                    display: 'inline-flex',
                    alignItems: 'center',
                    gap: 5,
                    padding: '2.5px 8px',
                    borderRadius: 999,
                    background: 'rgba(16, 185, 129, 0.14)',
                    border: '1px solid rgba(16, 185, 129, 0.34)',
                    color: '#34D399',
                    fontSize: 10.5,
                    fontWeight: 600,
                  }}
                >
                  <span
                    style={{
                      width: 5,
                      height: 5,
                      borderRadius: '50%',
                      background: '#10B981',
                    }}
                  />
                  Active
                </span>
                {/* Crisp Contactless NFC Wave SVG Emblem */}
                <svg
                  width="18"
                  height="18"
                  viewBox="0 0 24 24"
                  fill="none"
                  aria-label="Sans contact NFC"
                  style={{ color: '#CBD5E1', opacity: 0.85 }}
                >
                  <path
                    d="M8.5 9.5C9.8 10.8 9.8 13.2 8.5 14.5"
                    stroke="currentColor"
                    strokeWidth="1.7"
                    strokeLinecap="round"
                  />
                  <path
                    d="M11.7 7.2C14.1 9.6 14.1 14.4 11.7 16.8"
                    stroke="currentColor"
                    strokeWidth="1.7"
                    strokeLinecap="round"
                  />
                  <path
                    d="M15 4.8C18.6 8.4 18.6 15.6 15 19.2"
                    stroke="currentColor"
                    strokeWidth="1.7"
                    strokeLinecap="round"
                  />
                </svg>
              </div>
            </div>

            {/* EMV Titanium Chip + PAN */}
            <div style={{ position: 'relative', zIndex: 1, display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10 }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                <div className="vault-card-chip" aria-hidden="true" />

                <div
                  className="vault-card-pan mono tabular-nums"
                  id="vault-primary-card-pan"
                  style={{
                    fontSize: 15.5,
                    fontWeight: 600,
                    letterSpacing: '0.09em',
                    color: '#F8FAFC',
                  }}
                >
                  {cardRevealed ? DEMO_FULL_PAN : DEMO_MASKED_PAN}
                </div>
              </div>

              <span
                style={{
                  color: 'var(--text-secondary)',
                  display: 'inline-flex',
                  alignItems: 'center',
                }}
                title={cardRevealed ? 'Masquer' : 'Afficher les numéros'}
              >
                {cardRevealed ? <EyeOff size={15} /> : <Eye size={15} />}
              </span>
            </div>

            {/* Card Footer: Expiry, CVV & 1-Click Copy PAN / CVV */}
            <div
              style={{
                position: 'relative',
                zIndex: 1,
                display: 'flex',
                alignItems: 'flex-end',
                justifyContent: 'space-between',
                gap: 8,
              }}
            >
              <div style={{ display: 'flex', alignItems: 'center', gap: 16 }}>
                <div>
                  <div style={{ fontSize: 9.5, letterSpacing: '0.06em', color: 'var(--text-muted)' }}>
                    EXPIRE FIN
                  </div>
                  <div className="mono tabular-nums" style={{ fontSize: 12.5, fontWeight: 600, color: '#E2E8F0' }}>
                    {DEMO_EXPIRY}
                  </div>
                </div>
                <div>
                  <div style={{ fontSize: 9.5, letterSpacing: '0.06em', color: 'var(--text-muted)' }}>
                    CVV
                  </div>
                  <div className="mono tabular-nums" style={{ fontSize: 12.5, fontWeight: 600, color: '#E2E8F0' }}>
                    {cardRevealed ? DEMO_CVV : '•••'}
                  </div>
                </div>
              </div>

              {cardRevealed ? (
                <div style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  <button
                    type="button"
                    id="btn-copy-primary-card"
                    onClick={(e) => handleCopyCardField(e, 'pan')}
                    className={`titanium-copy-pill ${copiedField === 'pan' ? 'is-copied' : ''}`}
                  >
                    {copiedField === 'pan' ? <Check size={11} /> : <Copy size={11} />}
                    <span>{copiedField === 'pan' ? 'N° copié' : 'Copier n°'}</span>
                  </button>
                  <button
                    type="button"
                    id="btn-copy-primary-cvv"
                    onClick={(e) => handleCopyCardField(e, 'cvv')}
                    className={`titanium-copy-pill ${copiedField === 'cvv' ? 'is-copied' : ''}`}
                  >
                    {copiedField === 'cvv' ? <Check size={11} /> : <Copy size={11} />}
                    <span>{copiedField === 'cvv' ? 'CVV copié' : 'CVV'}</span>
                  </button>
                </div>
              ) : (
                <span style={{ fontSize: 10.5, color: 'var(--text-muted)' }}>
                  Toucher pour révéler
                </span>
              )}
            </div>
          </div>

          {/* Quick Action Row right below the card */}
          <div
            style={{
              display: 'grid',
              gridTemplateColumns: 'repeat(4, minmax(0, 1fr))',
              gap: 7,
            }}
          >
            <button
              type="button"
              id="btn-vault-quick-pay"
              onClick={() => handleOpenQuickPayMode('send')}
              style={{
                display: 'flex',
                flexDirection: 'column',
                alignItems: 'center',
                gap: 5,
                padding: '10px 4px',
                borderRadius: 14,
                background: 'var(--accent-action-soft)',
                border: '1px solid var(--accent-action-border)',
                color: '#F8FAFC',
                transition: 'transform 120ms ease, background 140ms ease',
              }}
            >
              <ArrowUpRight size={16} color="#60A5FA" />
              <span style={{ fontSize: 11, fontWeight: 600 }}>Envoyer</span>
            </button>

            <button
              type="button"
              id="btn-vault-receive"
              onClick={() => handleOpenQuickPayMode('receive')}
              style={{
                display: 'flex',
                flexDirection: 'column',
                alignItems: 'center',
                gap: 5,
                padding: '10px 4px',
                borderRadius: 14,
                background: 'var(--bg-surface-subtle)',
                border: '1px solid var(--border-subtle)',
                color: 'var(--text-primary)',
                transition: 'transform 120ms ease, border-color 140ms ease',
              }}
            >
              <ArrowDownLeft size={16} color="#34D399" />
              <span style={{ fontSize: 11, fontWeight: 600 }}>Recevoir</span>
            </button>

            <button
              type="button"
              id="btn-vault-ephemeral"
              disabled={creatingEphemeral}
              onClick={() => void handleGenerateEphemeralCard()}
              style={{
                display: 'flex',
                flexDirection: 'column',
                alignItems: 'center',
                gap: 5,
                padding: '10px 4px',
                borderRadius: 14,
                background: ephemeralCard ? 'var(--accent-finance-soft)' : 'var(--bg-surface-subtle)',
                border: `1px solid ${ephemeralCard ? 'var(--accent-finance-border)' : 'var(--border-subtle)'}`,
                color: 'var(--text-primary)',
                transition: 'transform 120ms ease, border-color 140ms ease',
              }}
            >
              <Sparkles size={16} color="#34D399" />
              <span style={{ fontSize: 11, fontWeight: 600 }}>
                {creatingEphemeral ? 'Création…' : 'Éphémère'}
              </span>
            </button>

            <button
              type="button"
              id="btn-vault-split"
              onClick={() => {
                tactileFeedback.playTap('light');
                if (onTriggerIntent) {
                  onTriggerIntent('split 48 3');
                } else {
                  handleOpenQuickPayMode('send');
                }
              }}
              style={{
                display: 'flex',
                flexDirection: 'column',
                alignItems: 'center',
                gap: 5,
                padding: '10px 4px',
                borderRadius: 14,
                background: 'var(--bg-surface-subtle)',
                border: '1px solid var(--border-subtle)',
                color: 'var(--text-primary)',
                transition: 'transform 120ms ease, border-color 140ms ease',
              }}
            >
              <Split size={16} color="#FBBF24" />
              <span style={{ fontSize: 11, fontWeight: 600 }}>Partager</span>
            </button>
          </div>

          {/* Inline Single-Use Ephemeral Card Drawer (when generated) */}
          {ephemeralCard && (
            <div
              id="vault-inline-ephemeral-card"
              style={{
                padding: '12px 13px',
                borderRadius: 15,
                background: 'linear-gradient(145deg, rgba(16, 185, 129, 0.12) 0%, rgba(16, 23, 39, 0.96) 100%)',
                border: '1px solid var(--accent-finance-border)',
                display: 'flex',
                flexDirection: 'column',
                gap: 10,
              }}
            >
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                  <Nfc size={14} color="#34D399" />
                  <span style={{ fontSize: 12, fontWeight: 600, color: '#34D399' }}>
                    Carte éphémère à usage unique
                  </span>
                </div>
                <button
                  type="button"
                  aria-label="Fermer la carte éphémère"
                  onClick={() => setEphemeralCard(null)}
                  style={{ color: 'var(--text-secondary)', display: 'inline-flex' }}
                >
                  <X size={14} />
                </button>
              </div>

              <div className="mono tabular-nums" style={{ fontSize: 14.5, fontWeight: 600, letterSpacing: '0.07em' }}>
                {ephemeralCard.masked_pan}
              </div>

              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', fontSize: 11.5 }}>
                <span className="mono tabular-nums" style={{ color: 'var(--text-secondary)' }}>
                  Exp {ephemeralCard.expiry} • CVV {ephemeralCard.cvv} • Max{' '}
                  {formatMinorCurrency(ephemeralCard.exact_amount_minor, ephemeralCard.currency)}
                </span>
                <button
                  type="button"
                  id="btn-copy-inline-ephemeral"
                  onClick={handleCopyEphemeral}
                  style={{
                    display: 'inline-flex',
                    alignItems: 'center',
                    gap: 4,
                    padding: '4px 9px',
                    borderRadius: 999,
                    background: 'var(--accent-finance)',
                    color: '#05130E',
                    fontSize: 11,
                    fontWeight: 700,
                  }}
                >
                  {copiedEphemeral ? <Check size={11} /> : <Copy size={11} />}
                  {copiedEphemeral ? 'Copié' : 'Copier'}
                </button>
              </div>
            </div>
          )}
        </section>

        {/* Interactive 7-Day Spending Sparkline & Category Breakdown */}
        <SpendingAnalyticsWidget analytics={liveAnalytics} />

        {/* Smart Subscriptions Shield (Abonnements protégés) */}
        <section aria-label="Abonnements protégés">
          <div className="section-heading" style={{ marginBottom: 9 }}>
            <span>Abonnements protégés</span>
            <span className="tabular-nums" style={{ fontSize: 11, color: 'var(--text-muted)' }}>
              {activeSubsCount}/{data.subscriptions.length} actifs
            </span>
          </div>

          <div className="sub-list">
            {data.subscriptions.map((sub) => {
              const norm = normalizeSubscriptionStatus(sub.status);
              const isBusy = busySubId === sub.id;
              const isFrozen = norm.type === 'frozen';
              const isCapped = norm.type === 'capped';
              const isCapOpen = expandedCapSubId === sub.id;

              const maxSliderEuros = Math.max(50, Math.ceil((sub.amount_minor / 100 + 20) / 5) * 5);
              const draftEuros =
                capDraftEuros[sub.id] ??
                Math.max(5, Math.min(maxSliderEuros, Math.round((norm.limit_minor ?? Math.max(sub.amount_minor, 1500)) / 100)));

              return (
                <div
                  key={sub.id}
                  id={`sub-card-${sub.id}`}
                  className={`sub-row ${
                    isFrozen ? 'sub-row--frozen' : isCapped ? 'sub-row--capped' : ''
                  }`}
                >
                  <div className="sub-row-top">
                    <div style={{ display: 'flex', alignItems: 'center', gap: 10, minWidth: 0 }}>
                      {renderBrandMonogram(sub.merchant_name, sub.category)}
                      <div style={{ minWidth: 0 }}>
                        <div
                          className="sub-name"
                          style={{
                            whiteSpace: 'nowrap',
                            overflow: 'hidden',
                            textOverflow: 'ellipsis',
                          }}
                        >
                          {sub.merchant_name}
                        </div>
                        <div className="sub-meta">
                          Renouvellement le {sub.renewal_date} •{' '}
                          <span className="mono">•••• {sub.virtual_card_last4}</span>
                        </div>
                      </div>
                    </div>

                    <div style={{ flexShrink: 0, textAlign: 'right' }}>
                      <div className="sub-price tabular-nums">
                        {formatMinorCurrency(sub.amount_minor, sub.currency)}
                      </div>
                      <div style={{ marginTop: 2 }}>
                        {norm.type === 'active' && (
                          <span className="badge badge--finance">Protégé</span>
                        )}
                        {isFrozen && (
                          <span className="badge badge--neutral">
                            <Snowflake size={10} /> Gelée
                          </span>
                        )}
                        {isCapped && (
                          <span className="badge badge--alert tabular-nums">
                            <SlidersHorizontal size={10} /> Max{' '}
                            {formatMinorCurrency(norm.limit_minor ?? sub.amount_minor, sub.currency)}
                          </span>
                        )}
                      </div>
                    </div>
                  </div>

                  {/* Crisp 1-Tap Freeze/Reactivate + Expandable Plafond Slider Controls */}
                  <div className="sub-controls">
                    <div style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                      <button
                        type="button"
                        id={isFrozen ? `sub-${sub.id}-active` : `sub-${sub.id}-frozen`}
                        disabled={isBusy}
                        onClick={() => handleStatusChange(sub.id, isFrozen ? 'active' : 'frozen')}
                        className={`micro-btn ${isFrozen ? 'micro-btn--finance' : ''}`}
                      >
                        <Snowflake size={11} />
                        {isFrozen ? 'Réactiver' : 'Geler'}
                      </button>

                      <button
                        type="button"
                        id={`sub-${sub.id}-capped`}
                        disabled={isBusy}
                        aria-expanded={isCapOpen}
                        onClick={() => toggleCapDrawer(sub)}
                        className={`micro-btn ${isCapped || isCapOpen ? 'micro-btn--alert' : ''}`}
                      >
                        <SlidersHorizontal size={11} />
                        Plafond
                      </button>
                    </div>

                    <span
                      style={{
                        fontSize: 10.5,
                        color: 'var(--text-muted)',
                        display: 'inline-flex',
                        alignItems: 'center',
                        gap: 4,
                      }}
                    >
                      <Lock size={10} />
                      {isBusy ? 'Mise à jour…' : 'Carte dédiée'}
                    </span>
                  </div>

                  {/* Expandable Interactive Range Slider Panel */}
                  {isCapOpen && (
                    <div
                      className="sub-cap-slider-wrap"
                      style={{
                        padding: '10px 11px',
                        borderRadius: 12,
                        background: 'var(--bg-canvas)',
                        border: '1px solid var(--border-crisp)',
                        display: 'flex',
                        flexDirection: 'column',
                        gap: 9,
                      }}
                    >
                      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', fontSize: 12 }}>
                        <span style={{ color: 'var(--text-secondary)', fontWeight: 500 }}>
                          Plafond mensuel autorisé
                        </span>
                        <strong className="tabular-nums" style={{ color: 'var(--accent-alert)' }}>
                          {formatMinorCurrency(draftEuros * 100, sub.currency)}
                        </strong>
                      </div>

                      <input
                        type="range"
                        id={`slider-cap-${sub.id}`}
                        className="liquid-slider"
                        min={5}
                        max={maxSliderEuros}
                        step={1}
                        value={draftEuros}
                        aria-label={`Plafond mensuel pour ${sub.merchant_name}`}
                        onChange={(e) => {
                          const nextVal = Number(e.target.value);
                          setCapDraftEuros((prev) => ({ ...prev, [sub.id]: nextVal }));
                        }}
                        style={{
                          width: '100%',
                          accentColor: '#F59E0B',
                          cursor: 'pointer',
                        }}
                      />

                      <div
                        className="tabular-nums"
                        style={{
                          display: 'flex',
                          justifyContent: 'space-between',
                          fontSize: 10.5,
                          color: 'var(--text-muted)',
                          marginTop: -4,
                        }}
                      >
                        <span>5 €</span>
                        <span>{Math.round(maxSliderEuros / 2)} €</span>
                        <span>{maxSliderEuros} €</span>
                      </div>

                      <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                        <button
                          type="button"
                          id={`btn-apply-cap-${sub.id}`}
                          disabled={isBusy}
                          onClick={async () => {
                            await handleStatusChange(sub.id, 'capped', draftEuros * 100);
                            setExpandedCapSubId(null);
                          }}
                          style={{
                            flex: 1,
                            height: 32,
                            borderRadius: 10,
                            background: 'var(--accent-alert)',
                            color: '#111827',
                            fontSize: 12,
                            fontWeight: 700,
                            display: 'inline-flex',
                            alignItems: 'center',
                            justifyContent: 'center',
                            gap: 5,
                          }}
                        >
                          <Check size={13} />
                          Appliquer le plafond
                        </button>

                        {isCapped && (
                          <button
                            type="button"
                            disabled={isBusy}
                            onClick={async () => {
                              await handleStatusChange(sub.id, 'active');
                              setExpandedCapSubId(null);
                            }}
                            style={{
                              height: 32,
                              padding: '0 10px',
                              borderRadius: 10,
                              background: 'var(--bg-surface-elevated)',
                              border: '1px solid var(--border-crisp)',
                              color: 'var(--text-secondary)',
                              fontSize: 11.5,
                              fontWeight: 600,
                            }}
                          >
                            Retirer
                          </button>
                        )}
                      </div>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        </section>

        {/* Recent Activity (Derniers mouvements -> Clickable for Digital Receipt) */}
        <section aria-label="Derniers mouvements">
          <div className="section-heading" style={{ marginBottom: 9 }}>
            <span>Derniers mouvements</span>
            <span style={{ fontSize: 11, color: 'var(--text-muted)' }}>
              Toucher pour le reçu
            </span>
          </div>

          <div className="tx-list" id="vault-recent-transactions">
            {data.recent_transactions.slice(0, 6).map((tx) => (
              <button
                key={tx.id}
                type="button"
                id={`tx-row-${tx.id}`}
                className="tx-row"
                onClick={() => {
                  tactileFeedback.playTap('light');
                  setSelectedReceipt({
                    ...tx,
                    category: formatTxCategory(tx.category),
                    timestamp: formatTxTimestamp(tx.timestamp),
                  });
                }}
                style={{
                  width: '100%',
                  textAlign: 'left',
                  transition: 'border-color 140ms ease, background 140ms ease',
                }}
              >
                <div style={{ display: 'flex', alignItems: 'center', gap: 10, minWidth: 0 }}>
                  <span
                    style={{
                      width: 34,
                      height: 34,
                      borderRadius: 10,
                      background: 'rgba(10, 15, 29, 0.55)',
                      border: '1px solid var(--border-subtle)',
                      display: 'inline-flex',
                      alignItems: 'center',
                      justifyContent: 'center',
                      flexShrink: 0,
                    }}
                  >
                    {renderTxIcon(tx)}
                  </span>
                  <div style={{ minWidth: 0 }}>
                    <div
                      className="tx-merchant"
                      style={{ whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}
                    >
                      {tx.merchant_name}
                    </div>
                    <div className="tx-time">
                      {formatTxCategory(tx.category)} • {formatTxTimestamp(tx.timestamp)}
                    </div>
                  </div>
                </div>

                <div style={{ display: 'inline-flex', alignItems: 'center', gap: 6, flexShrink: 0 }}>
                  <span className="tx-amount tabular-nums">
                    −{formatMinorCurrency(tx.amount_minor, tx.currency)}
                  </span>
                  <ChevronRight size={14} color="#64748B" />
                </div>
              </button>
            ))}
          </div>
        </section>
      </div>

      {/* Apple Cash × Revolut Send/Receive Sheet */}
      <QuickPaySheet
        open={quickPayState.open}
        initialMode={quickPayState.mode}
        remainingMinor={data.remaining_to_live_minor}
        currency={data.currency}
        onClose={() => setQuickPayState((prev) => ({ ...prev, open: false }))}
        onQuickPayP2P={onQuickPayP2P}
        onTriggerIntent={onTriggerIntent}
      />

      {/* Apple Wallet Digital Receipt Drawer */}
      <ReceiptSheet
        transaction={selectedReceipt}
        onClose={() => setSelectedReceipt(null)}
        onSplitTransaction={onSplitTransaction}
        onTriggerIntent={onTriggerIntent}
      />
    </article>
  );
};
