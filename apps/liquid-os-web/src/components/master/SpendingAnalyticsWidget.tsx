import React, { useMemo, useState } from 'react';
import { TrendingDown, TrendingUp } from 'lucide-react';
import { formatMinorCurrency } from '../../lib/format';
import { tactileFeedback } from '../../lib/haptics';
import type { SpendingAnalyticsResponse } from '../../lib/types';

export interface SpendingAnalyticsWidgetProps {
  analytics: SpendingAnalyticsResponse;
}

const COLOR_MAP: Record<string, { stroke: string; fill: string; soft: string; border: string; text: string }> = {
  emerald: {
    stroke: '#10B981',
    fill: '#10B981',
    soft: 'rgba(16, 185, 129, 0.14)',
    border: 'rgba(16, 185, 129, 0.34)',
    text: '#34D399',
  },
  cyan: {
    stroke: '#06B6D4',
    fill: '#06B6D4',
    soft: 'rgba(6, 182, 212, 0.14)',
    border: 'rgba(6, 182, 212, 0.34)',
    text: '#22D3EE',
  },
  violet: {
    stroke: '#8B5CF6',
    fill: '#8B5CF6',
    soft: 'rgba(139, 92, 246, 0.15)',
    border: 'rgba(139, 92, 246, 0.36)',
    text: '#A78BFA',
  },
  amber: {
    stroke: '#F59E0B',
    fill: '#F59E0B',
    soft: 'rgba(245, 158, 11, 0.14)',
    border: 'rgba(245, 158, 11, 0.34)',
    text: '#FBBF24',
  },
  blue: {
    stroke: '#3B82F6',
    fill: '#3B82F6',
    soft: 'rgba(59, 130, 246, 0.15)',
    border: 'rgba(59, 130, 246, 0.35)',
    text: '#60A5FA',
  },
};

const FALLBACK_COLORS = ['emerald', 'cyan', 'violet', 'amber', 'blue'];

function resolveCategoryStyle(token: string, idx: number) {
  const key = (token || '').toLowerCase();
  return COLOR_MAP[key] ?? COLOR_MAP[FALLBACK_COLORS[idx % FALLBACK_COLORS.length]];
}

function buildSmoothPath(points: Array<{ x: number; y: number }>): string {
  if (points.length === 0) return '';
  if (points.length === 1) return `M ${points[0].x} ${points[0].y}`;
  let d = `M ${points[0].x.toFixed(1)} ${points[0].y.toFixed(1)}`;
  for (let i = 0; i < points.length - 1; i += 1) {
    const p0 = points[Math.max(0, i - 1)];
    const p1 = points[i];
    const p2 = points[i + 1];
    const p3 = points[Math.min(points.length - 1, i + 2)];
    const cp1x = p1.x + (p2.x - p0.x) / 6;
    const cp1y = p1.y + (p2.y - p0.y) / 6;
    const cp2x = p2.x - (p3.x - p1.x) / 6;
    const cp2y = p2.y - (p3.y - p1.y) / 6;
    d += ` C ${cp1x.toFixed(1)} ${cp1y.toFixed(1)}, ${cp2x.toFixed(1)} ${cp2y.toFixed(1)}, ${p2.x.toFixed(1)} ${p2.y.toFixed(1)}`;
  }
  return d;
}

export const SpendingAnalyticsWidget: React.FC<SpendingAnalyticsWidgetProps> = ({ analytics }) => {
  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);
  const [activeCategory, setActiveCategory] = useState<string | null>(null);

  const chart = useMemo(() => {
    const series = analytics.daily_series ?? [];
    const width = 320;
    const height = 88;
    const padX = 16;
    const padTop = 14;
    const padBottom = 14;
    const usableW = width - padX * 2;
    const usableH = height - padTop - padBottom;

    const maxVal = Math.max(1000, ...series.map((d) => d.amount_minor));
    const minVal = Math.min(0, ...series.map((d) => d.amount_minor));
    const span = Math.max(1, maxVal - minVal);

    const coords = series.map((item, idx) => {
      const x =
        series.length <= 1 ? width / 2 : padX + (idx / (series.length - 1)) * usableW;
      const ratio = (item.amount_minor - minVal) / span;
      const y = padTop + (1 - ratio) * usableH;
      return { ...item, x, y };
    });

    const linePath = buildSmoothPath(coords);
    const areaPath =
      coords.length > 0
        ? `${linePath} L ${coords[coords.length - 1].x.toFixed(1)} ${(height - 4).toFixed(1)} L ${coords[0].x.toFixed(1)} ${(height - 4).toFixed(1)} Z`
        : '';

    const avgY = padTop + (1 - (analytics.daily_average_minor - minVal) / span) * usableH;

    return { width, height, coords, linePath, areaPath, avgY };
  }, [analytics.daily_average_minor, analytics.daily_series]);

  const activeIndex = hoveredIdx !== null ? hoveredIdx : Math.max(0, chart.coords.length - 1);
  const activePoint = chart.coords[activeIndex] ?? null;

  const deltaVsAvg = activePoint
    ? activePoint.amount_minor - analytics.daily_average_minor
    : 0;
  const isBelowAvg = deltaVsAvg <= 0;

  return (
    <section
      className="spending-widget"
      id="vault-spending-analytics"
      aria-label="Analyse des dépenses sur 7 jours"
    >
      {/* Header Row */}
      <div className="spending-widget__head">
        <div>
          <div className="spending-widget__kicker">Dépenses · 7 derniers jours</div>
          <div className="spending-widget__total-row">
            <span className="spending-widget__total tabular-nums" id="spending-7d-total">
              {formatMinorCurrency(analytics.total_7d_minor, analytics.currency)}
            </span>
            <span className="spending-widget__avg tabular-nums">
              moy. {formatMinorCurrency(analytics.daily_average_minor, analytics.currency)}/j
            </span>
          </div>
        </div>

        {analytics.frozen_subscriptions_monthly_minor > 0 ? (
          <span className="spending-widget__savings-pill tabular-nums" id="spending-frozen-savings">
            <TrendingDown size={11} />
            −{formatMinorCurrency(analytics.frozen_subscriptions_monthly_minor, analytics.currency)}/mois gelés
          </span>
        ) : (
          <span className={`spending-widget__trend-pill ${isBelowAvg ? 'is-good' : 'is-warn'}`}>
            {isBelowAvg ? <TrendingDown size={11} /> : <TrendingUp size={11} />}
            <span>{isBelowAvg ? 'Rythme calme' : 'Pic journalier'}</span>
          </span>
        )}
      </div>

      {/* Interactive Tooltip Banner */}
      {activePoint && (
        <div className="spending-tooltip-bar" id="spending-sparkline-tooltip">
          <div className="spending-tooltip-bar__left">
            <span className="spending-tooltip-day">{activePoint.day_label}</span>
            <span className="spending-tooltip-date tabular-nums">{activePoint.date}</span>
            <span className="spending-tooltip-dot" aria-hidden="true">·</span>
            <span className="spending-tooltip-count tabular-nums">
              {activePoint.tx_count} {activePoint.tx_count > 1 ? 'opérations' : 'opération'}
            </span>
          </div>
          <strong className="spending-tooltip-amount tabular-nums">
            {formatMinorCurrency(activePoint.amount_minor, analytics.currency)}
          </strong>
        </div>
      )}

      {/* Custom Crisp SVG 7-Day Sparkline */}
      <div
        className="spending-sparkline-wrap"
        onMouseLeave={() => setHoveredIdx(null)}
      >
        <svg
          viewBox={`0 0 ${chart.width} ${chart.height}`}
          className="spending-sparkline-svg"
          role="img"
          aria-label="Courbe des dépenses quotidiennes sur 7 jours"
        >
          <defs>
            <linearGradient id="qelyaSparkArea" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="#10B981" stopOpacity="0.34" />
              <stop offset="70%" stopColor="#10B981" stopOpacity="0.06" />
              <stop offset="100%" stopColor="#10B981" stopOpacity="0" />
            </linearGradient>
            <linearGradient id="qelyaSparkStroke" x1="0" y1="0" x2="1" y2="0">
              <stop offset="0%" stopColor="#06B6D4" />
              <stop offset="55%" stopColor="#10B981" />
              <stop offset="100%" stopColor="#34D399" />
            </linearGradient>
          </defs>

          {/* Dashed daily average baseline */}
          <line
            x1="12"
            x2={chart.width - 12}
            y1={chart.avgY}
            y2={chart.avgY}
            stroke="rgba(148, 163, 184, 0.24)"
            strokeWidth="1"
            strokeDasharray="3 4"
          />

          {/* Area fill */}
          {chart.areaPath && <path d={chart.areaPath} fill="url(#qelyaSparkArea)" />}

          {/* Smooth cubic spline line */}
          {chart.linePath && (
            <path
              d={chart.linePath}
              fill="none"
              stroke="url(#qelyaSparkStroke)"
              strokeWidth="2.4"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          )}

          {/* Vertical guide line on hovered/active point */}
          {activePoint && (
            <line
              x1={activePoint.x}
              x2={activePoint.x}
              y1="8"
              y2={chart.height - 6}
              stroke="rgba(52, 211, 153, 0.32)"
              strokeWidth="1"
              strokeDasharray="2 3"
            />
          )}

          {/* Interactive hit points */}
          {chart.coords.map((pt, idx) => {
            const isSelected = idx === activeIndex;
            return (
              <g
                key={`${pt.date}-${idx}`}
                className="spending-point-group"
                onMouseEnter={() => setHoveredIdx(idx)}
                onClick={() => {
                  tactileFeedback.playTap('light');
                  setHoveredIdx(idx);
                }}
                role="button"
                tabIndex={0}
                aria-label={`${pt.day_label} : ${formatMinorCurrency(pt.amount_minor, analytics.currency)}`}
                onFocus={() => setHoveredIdx(idx)}
              >
                <circle cx={pt.x} cy={pt.y} r="14" fill="transparent" />
                {isSelected && (
                  <circle
                    cx={pt.x}
                    cy={pt.y}
                    r="7"
                    fill="rgba(16, 185, 129, 0.22)"
                    stroke="rgba(52, 211, 153, 0.5)"
                    strokeWidth="1"
                  />
                )}
                <circle
                  cx={pt.x}
                  cy={pt.y}
                  r={isSelected ? 4 : 2.6}
                  fill={isSelected ? '#34D399' : '#0E1526'}
                  stroke={isSelected ? '#F8FAFC' : '#10B981'}
                  strokeWidth={isSelected ? 1.8 : 1.6}
                />
              </g>
            );
          })}
        </svg>

        {/* X-Axis Day Labels */}
        <div className="spending-axis-row">
          {chart.coords.map((pt, idx) => (
            <button
              key={`axis-${pt.date}-${idx}`}
              type="button"
              className={`spending-axis-day ${idx === activeIndex ? 'is-active' : ''}`}
              onMouseEnter={() => setHoveredIdx(idx)}
              onClick={() => {
                tactileFeedback.playTap('light');
                setHoveredIdx(idx);
              }}
            >
              {pt.day_label}
            </button>
          ))}
        </div>
      </div>

      {/* Category Breakdown Stacked Bar & Interactive Legend */}
      {analytics.categories.length > 0 && (
        <div className="spending-categories">
          <div className="spending-cat-bar" role="presentation">
            {analytics.categories.map((cat, idx) => {
              const palette = resolveCategoryStyle(cat.color_token, idx);
              const dimmed = activeCategory !== null && activeCategory !== cat.category;
              return (
                <span
                  key={cat.category}
                  className="spending-cat-bar__seg"
                  style={{
                    width: `${Math.max(6, cat.percentage)}%`,
                    background: palette.fill,
                    opacity: dimmed ? 0.3 : 1,
                  }}
                  onMouseEnter={() => setActiveCategory(cat.category)}
                  onMouseLeave={() => setActiveCategory(null)}
                />
              );
            })}
          </div>

          <div className="spending-cat-grid">
            {analytics.categories.map((cat, idx) => {
              const palette = resolveCategoryStyle(cat.color_token, idx);
              const isHighlighted = activeCategory === cat.category;
              return (
                <button
                  key={cat.category}
                  type="button"
                  className={`spending-cat-pill ${isHighlighted ? 'is-highlighted' : ''}`}
                  style={
                    isHighlighted
                      ? { background: palette.soft, borderColor: palette.border }
                      : undefined
                  }
                  onMouseEnter={() => setActiveCategory(cat.category)}
                  onMouseLeave={() => setActiveCategory(null)}
                  onClick={() => {
                    tactileFeedback.playTap('light');
                    setActiveCategory((prev) => (prev === cat.category ? null : cat.category));
                  }}
                >
                  <span
                    className="spending-cat-dot"
                    style={{ background: palette.fill }}
                    aria-hidden="true"
                  />
                  <span className="spending-cat-name">{cat.category}</span>
                  <span className="spending-cat-val tabular-nums">
                    {formatMinorCurrency(cat.amount_minor, analytics.currency)}
                  </span>
                  <span className="spending-cat-pct tabular-nums">
                    {Math.round(cat.percentage)}%
                  </span>
                </button>
              );
            })}
          </div>
        </div>
      )}
    </section>
  );
};
