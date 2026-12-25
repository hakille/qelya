import React, { useCallback, useEffect, useId, useState } from 'react';
import { RefreshCw, TrendingDown, TrendingUp } from 'lucide-react';
import { apiGetMarkets } from '../../lib/api';
import { tactileFeedback } from '../../lib/haptics';
import { fallbackMarkets } from '../../lib/offlineFallback';
import type { MarketAssetDto, MarketsResponse } from '../../lib/types';

interface MarketsSurfaceProps {
  currency: 'EUR' | 'USD';
  onChangeCurrency: (currency: 'EUR' | 'USD') => void;
  refreshSignal?: number;
  onNotifyToast?: (msg: string) => void;
}

function formatAssetPrice(value: number, currency: 'EUR' | 'USD'): string {
  const decimals = value >= 1000 ? 0 : value >= 100 ? 1 : 2;
  const formatted = new Intl.NumberFormat('fr-FR', {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  }).format(value);
  return currency === 'EUR' ? `${formatted} €` : `$${formatted}`;
}

function formatDeltaPct(pct: number): string {
  const sign = pct >= 0 ? '+' : '';
  return `${sign}${pct.toFixed(2).replace('.', ',')} %`;
}

function getAssetAccent(symbol: string): { bg: string; border: string; fg: string } {
  const s = symbol.toUpperCase();
  if (s === 'BTC') {
    return {
      bg: 'rgba(245, 158, 11, 0.16)',
      border: 'rgba(245, 158, 11, 0.36)',
      fg: '#FBBF24',
    };
  }
  if (s === 'ETH') {
    return {
      bg: 'rgba(99, 102, 241, 0.18)',
      border: 'rgba(129, 140, 248, 0.38)',
      fg: '#A5B4FC',
    };
  }
  if (s === 'SOL') {
    return {
      bg: 'rgba(16, 185, 129, 0.16)',
      border: 'rgba(52, 211, 153, 0.36)',
      fg: '#34D399',
    };
  }
  return {
    bg: 'rgba(234, 179, 8, 0.16)',
    border: 'rgba(250, 204, 21, 0.34)',
    fg: '#FDE047',
  };
}

const AssetSparkline: React.FC<{
  points: number[];
  positive: boolean;
  uid: string;
}> = ({ points, positive, uid }) => {
  const safePoints = points.length >= 2 ? points : [100, 101, 100.5, 102, 101.8, 103];
  const width = 144;
  const height = 44;
  const padX = 4;
  const padY = 6;
  const min = Math.min(...safePoints);
  const max = Math.max(...safePoints);
  const span = max - min || 1;

  const coords = safePoints.map((val, idx) => {
    const x = padX + (idx / (safePoints.length - 1)) * (width - padX * 2);
    const y = padY + (1 - (val - min) / span) * (height - padY * 2);
    return { x, y };
  });

  // Smooth curve through consecutive midpoints
  let linePath = `M ${coords[0].x.toFixed(1)} ${coords[0].y.toFixed(1)}`;
  for (let i = 1; i < coords.length; i += 1) {
    const prev = coords[i - 1];
    const curr = coords[i];
    const mx = ((prev.x + curr.x) / 2).toFixed(1);
    const my = ((prev.y + curr.y) / 2).toFixed(1);
    linePath += ` Q ${prev.x.toFixed(1)} ${prev.y.toFixed(1)} ${mx} ${my}`;
  }
  const last = coords[coords.length - 1];
  linePath += ` L ${last.x.toFixed(1)} ${last.y.toFixed(1)}`;

  const areaPath = `${linePath} L ${last.x.toFixed(1)} ${height} L ${coords[0].x.toFixed(1)} ${height} Z`;
  const strokeColor = positive ? '#34D399' : '#FB7185';
  const gradId = `spark-fill-${uid}`;

  return (
    <svg
      className="qelya-v7-sparkline"
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="none"
      fill="none"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={strokeColor} stopOpacity="0.28" />
          <stop offset="100%" stopColor={strokeColor} stopOpacity="0" />
        </linearGradient>
      </defs>
      <path d={areaPath} fill={`url(#${gradId})`} />
      <path
        d={linePath}
        stroke={strokeColor}
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <circle cx={last.x} cy={last.y} r="3" fill={strokeColor} />
    </svg>
  );
};

export const MarketsSurface: React.FC<MarketsSurfaceProps> = ({
  currency,
  onChangeCurrency,
  refreshSignal = 0,
  onNotifyToast,
}) => {
  const baseUid = useId().replace(/:/g, '');
  const [markets, setMarkets] = useState<MarketsResponse>(() => fallbackMarkets());
  const [loading, setLoading] = useState(false);

  const loadMarkets = useCallback(
    async (notify = false) => {
      setLoading(true);
      try {
        const res = await apiGetMarkets();
        setMarkets(res.data);
        if (notify) {
          onNotifyToast?.(res.data.live ? 'Cours actualisés en direct' : 'Cours de référence mis à jour');
        }
      } finally {
        setLoading(false);
      }
    },
    [onNotifyToast]
  );

  useEffect(() => {
    void loadMarkets(false);
  }, [loadMarkets, refreshSignal]);

  const updatedLabel = (() => {
    try {
      const dt = new Date(markets.updated_at);
      if (Number.isNaN(dt.getTime())) return 'Maintenant';
      return dt.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });
    } catch {
      return 'Maintenant';
    }
  })();

  return (
    <article
      className="master-card qelya-v7-surface-card qelya-v7-markets-card"
      id="surface-markets-card"
      aria-label="Marchés en direct"
    >
      <div className="master-card-scroll qelya-v7-markets-scroll">
        <header className="qelya-v7-surface-head qelya-v7-surface-head--wrap">
          <div className="qelya-v7-surface-title-group">
            <span className="qelya-v7-surface-icon qelya-v7-surface-icon--markets" aria-hidden="true">
              <TrendingUp size={17} strokeWidth={2} />
            </span>
            <div>
              <h2 className="qelya-v7-surface-title">Marchés en direct</h2>
              <p className="qelya-v7-surface-sub">
                <span
                  className={`qelya-v7-live-dot${markets.live ? '' : ' qelya-v7-live-dot--muted'}`}
                  aria-hidden="true"
                />
                {markets.live ? 'Cours en direct' : 'Cours indicatifs'} · {updatedLabel}
              </p>
            </div>
          </div>

          <div className="qelya-v7-markets-actions">
            <div className="qelya-v7-currency-toggle" role="group" aria-label="Devise d'affichage">
              {(['EUR', 'USD'] as const).map((curr) => (
                <button
                  key={curr}
                  type="button"
                  id={`btn-markets-curr-${curr.toLowerCase()}`}
                  className={`qelya-v7-curr-btn${currency === curr ? ' qelya-v7-curr-btn--active' : ''}`}
                  aria-pressed={currency === curr}
                  onClick={() => {
                    tactileFeedback.playTap('light');
                    onChangeCurrency(curr);
                  }}
                >
                  {curr}
                </button>
              ))}
            </div>

            <button
              type="button"
              id="btn-markets-refresh"
              className="qelya-v7-icon-pill-btn"
              disabled={loading}
              onClick={() => {
                tactileFeedback.playTap('light');
                void loadMarkets(true);
              }}
              aria-label="Actualiser les cours"
              title="Actualiser"
            >
              <RefreshCw size={14} className={loading ? 'qelya-v7-spin' : undefined} />
            </button>
          </div>
        </header>

        <div className="qelya-v7-markets-grid">
          {markets.assets.map((asset: MarketAssetDto) => {
            const price = currency === 'EUR' ? asset.price_eur : asset.price_usd;
            const positive = asset.change_24h_pct >= 0;
            const accent = getAssetAccent(asset.symbol);
            return (
              <div
                key={asset.id || asset.symbol}
                className="qelya-v7-asset-card"
                id={`market-asset-${asset.symbol.toLowerCase()}`}
              >
                <div className="qelya-v7-asset-top">
                  <div className="qelya-v7-asset-id">
                    <span
                      className="qelya-v7-asset-badge"
                      style={{
                        background: accent.bg,
                        borderColor: accent.border,
                        color: accent.fg,
                      }}
                    >
                      {asset.symbol}
                    </span>
                    <div>
                      <div className="qelya-v7-asset-name">{asset.name}</div>
                      <div className="qelya-v7-asset-ticker">{asset.symbol}</div>
                    </div>
                  </div>

                  <span
                    className={`qelya-v7-delta-badge tabular-nums${
                      positive ? ' qelya-v7-delta-badge--up' : ' qelya-v7-delta-badge--down'
                    }`}
                  >
                    {positive ? <TrendingUp size={11} /> : <TrendingDown size={11} />}
                    {formatDeltaPct(asset.change_24h_pct)}
                  </span>
                </div>

                <div className="qelya-v7-asset-price tabular-nums">
                  {formatAssetPrice(price, currency)}
                </div>

                <AssetSparkline
                  points={asset.sparkline}
                  positive={positive}
                  uid={`${baseUid}-${asset.symbol}`}
                />
              </div>
            );
          })}
        </div>

        <p className="qelya-v7-surface-footnote">
          Variation glissante sur 24 heures · Dites « en USD » ou « en EUR » pour basculer
        </p>
      </div>
    </article>
  );
};
