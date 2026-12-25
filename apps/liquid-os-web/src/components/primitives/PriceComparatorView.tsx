import React, { useState } from 'react';
import { Check, Copy, CreditCard, ShieldCheck, TrendingDown } from 'lucide-react';
import { apiCreateSingleUseCard } from '../../lib/api';
import { formatMinorCurrency } from '../../lib/format';
import { tactileFeedback } from '../../lib/haptics';
import type { PriceComparator, SingleUseVirtualCard } from '../../lib/types';

interface PriceComparatorViewProps {
  data: PriceComparator;
  onCreateVirtualCard?: (
    merchantName: string,
    amountMinor: number,
    currency: string
  ) => Promise<void | SingleUseVirtualCard | null>;
  onVirtualCardCreated?: (card: SingleUseVirtualCard) => void;
}

export const PriceComparatorView: React.FC<PriceComparatorViewProps> = ({
  data,
  onVirtualCardCreated,
}) => {
  const [creating, setCreating] = useState(false);
  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);
  const [issuedCard, setIssuedCard] = useState<SingleUseVirtualCard | null>(null);
  const [copiedPan, setCopiedPan] = useState(false);
  const [copiedCvv, setCopiedCvv] = useState(false);

  const savings = Math.max(0, data.store_price_minor - data.best_online_minor);
  const savingsPct =
    data.store_price_minor > 0 ? Math.round((savings / data.store_price_minor) * 100) : 0;

  // Build interactive SVG 6-month price chart coordinates
  const pts =
    data.price_history.length > 0
      ? data.price_history
      : [{ date_label: 'Actuel', price_minor: data.best_online_minor }];
  const prices = pts.map((p) => p.price_minor);
  const minP = Math.min(...prices);
  const maxP = Math.max(...prices);
  const range = Math.max(100, maxP - minP);

  const width = 300;
  const height = 94;
  const padX = 20;
  const padTop = 24;
  const padBottom = 18;

  const coords = pts.map((pt, idx) => {
    const x = pts.length === 1 ? width / 2 : padX + (idx / (pts.length - 1)) * (width - padX * 2);
    const y = padTop + ((maxP - pt.price_minor) / range) * (height - padTop - padBottom);
    return { x, y, pt };
  });

  const linePath = coords
    .map((c, idx) => `${idx === 0 ? 'M' : 'L'} ${c.x.toFixed(1)} ${c.y.toFixed(1)}`)
    .join(' ');
  const areaPath =
    coords.length > 1
      ? `${linePath} L ${coords[coords.length - 1].x.toFixed(1)} ${height - padBottom} L ${coords[0].x.toFixed(1)} ${height - padBottom} Z`
      : '';

  const activePoint = hoveredIdx !== null ? coords[hoveredIdx] : null;

  const handleCreateCard = async () => {
    if (creating) return;
    setCreating(true);
    try {
      const res = await apiCreateSingleUseCard(
        data.merchant_online,
        data.best_online_minor,
        data.currency
      );
      setIssuedCard(res.data.virtual_card);
      onVirtualCardCreated?.(res.data.virtual_card);
      tactileFeedback.playSettledChime();
    } finally {
      setCreating(false);
    }
  };

  const handleCopyPan = () => {
    if (!issuedCard) return;
    void navigator.clipboard?.writeText(issuedCard.masked_pan).catch(() => {});
    setCopiedPan(true);
    setTimeout(() => setCopiedPan(false), 1800);
  };

  const handleCopyCvv = () => {
    if (!issuedCard) return;
    void navigator.clipboard?.writeText(issuedCard.cvv).catch(() => {});
    setCopiedCvv(true);
    setTimeout(() => setCopiedCvv(false), 1800);
  };

  return (
    <div className="prim-price-comp" id="primitive-price-comparator">
      <div style={{ display: 'flex', alignItems: 'flex-start', justifyContent: 'space-between', gap: 10 }}>
        <div>
          <div style={{ fontSize: 14, fontWeight: 650, color: 'var(--text-primary)' }}>
            {data.product_name}
          </div>
          <div style={{ fontSize: 11, color: 'var(--text-secondary)', marginTop: 2 }}>
            Suivi 6 mois • {data.merchant_online}
          </div>
        </div>
        {savings > 0 && (
          <span className="badge badge--finance tabular-nums" style={{ flexShrink: 0 }}>
            <TrendingDown size={12} />
            Économisez {formatMinorCurrency(savings, data.currency)}
          </span>
        )}
      </div>

      <div className="price-compare-grid">
        <div className="price-tile">
          <span style={{ fontSize: 10.5, color: 'var(--text-muted)' }}>Prix en boutique</span>
          <span
            className="tabular-nums"
            style={{
              fontSize: 15.5,
              fontWeight: 600,
              color: 'var(--text-secondary)',
              textDecoration: savings > 0 ? 'line-through' : 'none',
            }}
          >
            {formatMinorCurrency(data.store_price_minor, data.currency)}
          </span>
        </div>
        <div className="price-tile price-tile--best">
          <span style={{ fontSize: 10.5, color: 'var(--accent-finance)', fontWeight: 600 }}>
            Meilleur prix {savingsPct > 0 ? `(−${savingsPct}%)` : ''}
          </span>
          <span className="tabular-nums" style={{ fontSize: 17.5, fontWeight: 700, color: 'var(--text-primary)' }}>
            {formatMinorCurrency(data.best_online_minor, data.currency)}
          </span>
        </div>
      </div>

      {/* Interactive Hoverable 6-Month SVG Price Chart */}
      <div className="price-chart-wrap" onMouseLeave={() => setHoveredIdx(null)}>
        <div
          style={{
            display: 'flex',
            justifyContent: 'space-between',
            alignItems: 'center',
            fontSize: 10.5,
            color: 'var(--text-muted)',
            marginBottom: 4,
          }}
        >
          <span>Évolution sur 6 mois</span>
          <span className="mono tabular-nums" style={{ color: 'var(--accent-finance)', fontWeight: 600 }}>
            {activePoint
              ? `${activePoint.pt.date_label} • ${formatMinorCurrency(activePoint.pt.price_minor, data.currency)}`
              : `Plus bas : ${formatMinorCurrency(minP, data.currency)}`}
          </span>
        </div>

        <svg
          viewBox={`0 0 ${width} ${height}`}
          style={{ width: '100%', height: 94, display: 'block', overflow: 'visible' }}
          role="img"
          aria-label="Historique de prix sur 6 mois"
        >
          <defs>
            <linearGradient id="priceAreaGrad" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="#10B981" stopOpacity="0.26" />
              <stop offset="100%" stopColor="#10B981" stopOpacity="0.0" />
            </linearGradient>
          </defs>

          {areaPath && <path d={areaPath} fill="url(#priceAreaGrad)" />}
          <path
            d={linePath}
            fill="none"
            stroke="#10B981"
            strokeWidth="2.2"
            strokeLinecap="round"
            strokeLinejoin="round"
          />

          {/* Active Vertical Hairline */}
          {activePoint && (
            <line
              x1={activePoint.x}
              y1={padTop - 4}
              x2={activePoint.x}
              y2={height - padBottom}
              stroke="#3B82F6"
              strokeOpacity="0.55"
              strokeWidth="1"
              strokeDasharray="3 3"
            />
          )}

          {coords.map((c, idx) => {
            const isHovered = hoveredIdx === idx;
            const isLast = idx === coords.length - 1;
            const hitWidth = coords.length > 1 ? (width - padX * 2) / (coords.length - 1) : 60;
            return (
              <g
                key={c.pt.date_label + idx}
                style={{ cursor: 'pointer' }}
                onMouseEnter={() => setHoveredIdx(idx)}
                onClick={() => setHoveredIdx(isHovered ? null : idx)}
              >
                {/* Invisible Generous Hover/Tap Hit Zone */}
                <rect
                  x={c.x - hitWidth / 2}
                  y={0}
                  width={hitWidth}
                  height={height}
                  fill="transparent"
                />
                {isHovered && (
                  <circle cx={c.x} cy={c.y} r={8.5} fill="rgba(16, 185, 129, 0.2)" />
                )}
                <circle
                  cx={c.x}
                  cy={c.y}
                  r={isHovered ? 4.6 : isLast ? 3.8 : 2.6}
                  fill={isHovered || isLast ? '#10B981' : '#0A0F1D'}
                  stroke="#10B981"
                  strokeWidth="1.8"
                />
                <text
                  x={c.x}
                  y={height - 3}
                  textAnchor="middle"
                  fill={isHovered ? '#F8FAFC' : '#64748B'}
                  fontSize="9"
                  fontWeight={isHovered ? '600' : '400'}
                  fontFamily="JetBrains Mono, monospace"
                >
                  {c.pt.date_label}
                </text>
              </g>
            );
          })}

          {/* Crisp Floating Tooltip Pill for Hovered Month */}
          {activePoint && (() => {
            const label = `${activePoint.pt.date_label} · ${formatMinorCurrency(
              activePoint.pt.price_minor,
              data.currency
            )}`;
            const pillW = Math.min(138, Math.max(84, label.length * 5.9 + 14));
            const pillH = 19;
            const pillX = Math.max(4, Math.min(width - pillW - 4, activePoint.x - pillW / 2));
            const pillY = Math.max(2, activePoint.y - pillH - 8);
            return (
              <g pointerEvents="none">
                <rect
                  x={pillX}
                  y={pillY}
                  width={pillW}
                  height={pillH}
                  rx="6"
                  fill="#0A0F1D"
                  fillOpacity="0.96"
                  stroke="#10B981"
                  strokeOpacity="0.7"
                  strokeWidth="1"
                />
                <text
                  x={pillX + pillW / 2}
                  y={pillY + 12.5}
                  textAnchor="middle"
                  fill="#F8FAFC"
                  fontSize="9.2"
                  fontWeight="600"
                  fontFamily="JetBrains Mono, monospace"
                >
                  {label}
                </text>
              </g>
            );
          })()}
        </svg>
      </div>

      {/* Inline Animated Dark-Titanium Ephemeral Card OR 1-Tap Trigger CTA */}
      {issuedCard ? (
        <div
          id="inline-single-use-card"
          className="virtual-card-plate vault-metal-card"
          style={{
            padding: 14,
            borderRadius: 15,
            background:
              'linear-gradient(145deg, #1A2742 0%, #0E1628 55%, #090F1D 100%)',
            border: '1px solid rgba(59, 130, 246, 0.45)',
            boxShadow: '0 14px 32px rgba(2, 6, 18, 0.65), inset 0 1px 0 rgba(248,250,252,0.08)',
            display: 'flex',
            flexDirection: 'column',
            gap: 11,
            animation: 'cardMaterialize 260ms cubic-bezier(0.22, 1, 0.36, 1)',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
            <span
              style={{
                display: 'inline-flex',
                alignItems: 'center',
                gap: 6,
                fontSize: 10.5,
                fontWeight: 650,
                letterSpacing: '0.06em',
                color: '#94A3B8',
              }}
            >
              <ShieldCheck size={13} color="#10B981" />
              CARTE ÉPHÉMÈRE • USAGE UNIQUE
            </span>
            <span className="badge badge--finance tabular-nums">
              Plafond {formatMinorCurrency(issuedCard.exact_amount_minor, issuedCard.currency)}
            </span>
          </div>

          <div
            className="virtual-card-pan tabular-nums"
            style={{ fontSize: 15.5, letterSpacing: '0.09em', color: '#F8FAFC' }}
          >
            {issuedCard.masked_pan}
          </div>

          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', fontSize: 11.5 }}>
            <div>
              <div style={{ fontSize: 9.5, color: '#64748B', letterSpacing: '0.05em' }}>MARCHAND</div>
              <div style={{ fontWeight: 600, color: '#F8FAFC', marginTop: 1 }}>{issuedCard.merchant_name}</div>
            </div>
            <div style={{ display: 'flex', gap: 14 }}>
              <div>
                <div style={{ fontSize: 9.5, color: '#64748B', letterSpacing: '0.05em' }}>EXP</div>
                <div className="mono tabular-nums" style={{ fontWeight: 600, color: '#F8FAFC', marginTop: 1 }}>
                  {issuedCard.expiry}
                </div>
              </div>
              <div>
                <div style={{ fontSize: 9.5, color: '#64748B', letterSpacing: '0.05em' }}>CVV</div>
                <div className="mono tabular-nums" style={{ fontWeight: 600, color: '#10B981', marginTop: 1 }}>
                  {issuedCard.cvv}
                </div>
              </div>
            </div>
          </div>

          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 7, marginTop: 2 }}>
            <button
              type="button"
              id="btn-copy-inline-pan"
              onClick={handleCopyPan}
              style={{
                height: 34,
                borderRadius: 10,
                background: copiedPan ? 'rgba(16, 185, 129, 0.2)' : '#3B82F6',
                border: `1px solid ${copiedPan ? 'rgba(16, 185, 129, 0.5)' : '#3B82F6'}`,
                color: copiedPan ? '#10B981' : '#F8FAFC',
                fontSize: 11.5,
                fontWeight: 600,
                display: 'inline-flex',
                alignItems: 'center',
                justifyContent: 'center',
                gap: 5,
              }}
            >
              {copiedPan ? <Check size={13} /> : <Copy size={13} />}
              <span>{copiedPan ? 'Numéro copié' : 'Copier numéro'}</span>
            </button>

            <button
              type="button"
              id="btn-copy-inline-cvv"
              onClick={handleCopyCvv}
              style={{
                height: 34,
                borderRadius: 10,
                background: copiedCvv ? 'rgba(16, 185, 129, 0.2)' : 'rgba(21, 29, 47, 0.9)',
                border: `1px solid ${copiedCvv ? 'rgba(16, 185, 129, 0.5)' : '#26324D'}`,
                color: copiedCvv ? '#10B981' : '#F8FAFC',
                fontSize: 11.5,
                fontWeight: 600,
                display: 'inline-flex',
                alignItems: 'center',
                justifyContent: 'center',
                gap: 5,
              }}
            >
              {copiedCvv ? <Check size={13} /> : <Copy size={13} />}
              <span>{copiedCvv ? 'CVV copié' : `Copier CVV (${issuedCard.cvv})`}</span>
            </button>
          </div>
        </div>
      ) : (
        data.single_use_card_ready && (
          <button
            type="button"
            id="btn-create-single-use-card"
            className="vcard-cta-btn"
            disabled={creating}
            onClick={() => void handleCreateCard()}
          >
            <CreditCard size={15} />
            <span>
              {creating ? 'Création de la carte…' : 'Créer une carte à usage unique'}
            </span>
            <ShieldCheck size={14} />
          </button>
        )
      )}
    </div>
  );
};
