import React, { useMemo, useState } from 'react';
import { Droplets, Sun, Wind, Sparkles } from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';

export interface HourlyWeather {
  hour: string;
  temp_c: number;
  precip_pct: number;
}

export interface DailyWeather {
  day: string;
  icon_kind: string;
  low_c: number;
  high_c: number;
  precip_pct: number;
}

export interface WeatherWidget {
  city: string;
  country: string;
  condition: string;
  icon_kind: string;
  temp_c: number;
  feels_like_c: number;
  humidity_pct: number;
  wind_kmh: number;
  uv_index: number;
  advice: string;
  hourly: HourlyWeather[];
  daily: DailyWeather[];
}

export interface WeatherWidgetViewProps {
  data: WeatherWidget;
}

type NormalizedWeatherIcon = 'sun' | 'partly_cloudy' | 'cloud' | 'rain' | 'storm' | 'snow' | 'night';

function normalizeIconKind(kind: string): NormalizedWeatherIcon {
  const k = kind.trim().toLowerCase();
  if (k === 'sun' || k === 'sunny' || k === 'clear' || k === 'clear_day') return 'sun';
  if (k === 'partly_cloudy' || k === 'partly-cloudy' || k === 'mostly_clear') return 'partly_cloudy';
  if (k === 'storm' || k === 'thunderstorm' || k === 'thunder') return 'storm';
  if (k === 'snow' || k === 'sleet' || k === 'blizzard') return 'snow';
  if (k === 'night' || k === 'clear_night' || k === 'moon') return 'night';
  if (k.includes('rain') || k.includes('drizzle') || k.includes('shower')) return 'rain';
  if (k.includes('cloud') || k.includes('overcast') || k.includes('fog')) return 'cloud';
  return 'partly_cloudy';
}

const WeatherGlyph: React.FC<{ kind: string; size?: number; uid: string }> = ({
  kind,
  size = 48,
  uid,
}) => {
  const normalized = normalizeIconKind(kind);

  switch (normalized) {
    case 'sun':
      return (
        <svg
          width={size}
          height={size}
          viewBox="0 0 48 48"
          fill="none"
          aria-hidden="true"
          className="wx-glyph"
        >
          <defs>
            <radialGradient id={`${uid}-sun`} cx="40%" cy="35%" r="65%">
              <stop offset="0%" stopColor="#FDE68A" />
              <stop offset="55%" stopColor="#F59E0B" />
              <stop offset="100%" stopColor="#D97706" />
            </radialGradient>
          </defs>
          <circle cx="24" cy="24" r="10.5" fill={`url(#${uid}-sun)`} />
          <g stroke="#FBBF24" strokeWidth="2.4" strokeLinecap="round" opacity="0.92">
            <line x1="24" y1="5.5" x2="24" y2="9.2" />
            <line x1="24" y1="38.8" x2="24" y2="42.5" />
            <line x1="5.5" y1="24" x2="9.2" y2="24" />
            <line x1="38.8" y1="24" x2="42.5" y2="24" />
            <line x1="10.9" y1="10.9" x2="13.5" y2="13.5" />
            <line x1="34.5" y1="34.5" x2="37.1" y2="37.1" />
            <line x1="37.1" y1="10.9" x2="34.5" y2="13.5" />
            <line x1="13.5" y1="34.5" x2="10.9" y2="37.1" />
          </g>
        </svg>
      );

    case 'partly_cloudy':
      return (
        <svg
          width={size}
          height={size}
          viewBox="0 0 48 48"
          fill="none"
          aria-hidden="true"
          className="wx-glyph"
        >
          <defs>
            <radialGradient id={`${uid}-pc-sun`} cx="40%" cy="35%" r="65%">
              <stop offset="0%" stopColor="#FDE68A" />
              <stop offset="100%" stopColor="#F59E0B" />
            </radialGradient>
            <linearGradient id={`${uid}-pc-cloud`} x1="0%" y1="0%" x2="0%" y2="100%">
              <stop offset="0%" stopColor="#F8FAFC" />
              <stop offset="100%" stopColor="#94A3B8" />
            </linearGradient>
          </defs>
          <circle cx="30" cy="17" r="7.5" fill={`url(#${uid}-pc-sun)`} />
          <g stroke="#FBBF24" strokeWidth="2" strokeLinecap="round" opacity="0.85">
            <line x1="30" y1="5.5" x2="30" y2="7.5" />
            <line x1="40.5" y1="17" x2="42.5" y2="17" />
            <line x1="37.6" y1="9.4" x2="39" y2="8" />
            <line x1="22.4" y1="9.4" x2="21" y2="8" />
          </g>
          <path
            d="M14.5 36.5h19.2a7.3 7.3 0 0 0 1.4-14.45A10.2 10.2 0 0 0 15.6 19.6a8.2 8.2 0 0 0-1.1 16.9Z"
            fill={`url(#${uid}-pc-cloud)`}
          />
        </svg>
      );

    case 'cloud':
      return (
        <svg
          width={size}
          height={size}
          viewBox="0 0 48 48"
          fill="none"
          aria-hidden="true"
          className="wx-glyph"
        >
          <defs>
            <linearGradient id={`${uid}-cl`} x1="0%" y1="0%" x2="0%" y2="100%">
              <stop offset="0%" stopColor="#E2E8F0" />
              <stop offset="100%" stopColor="#64748B" />
            </linearGradient>
          </defs>
          <path
            d="M13 35.5h22a8 8 0 0 0 1.5-15.85A11.2 11.2 0 0 0 15.1 17.1a9 9 0 0 0-2.1 18.4Z"
            fill={`url(#${uid}-cl)`}
          />
        </svg>
      );

    case 'rain':
      return (
        <svg
          width={size}
          height={size}
          viewBox="0 0 48 48"
          fill="none"
          aria-hidden="true"
          className="wx-glyph"
        >
          <defs>
            <linearGradient id={`${uid}-rn-cl`} x1="0%" y1="0%" x2="0%" y2="100%">
              <stop offset="0%" stopColor="#CBD5E1" />
              <stop offset="100%" stopColor="#64748B" />
            </linearGradient>
          </defs>
          <path
            d="M13 30.5h22a7.5 7.5 0 0 0 1.4-14.85A10.5 10.5 0 0 0 16 13.3a8.4 8.4 0 0 0-3 17.2Z"
            fill={`url(#${uid}-rn-cl)`}
          />
          <g stroke="#38BDF8" strokeWidth="2.4" strokeLinecap="round">
            <line x1="17.5" y1="34.5" x2="15.3" y2="40.5" />
            <line x1="25" y1="34.5" x2="22.8" y2="41.5" />
            <line x1="32.5" y1="34.5" x2="30.3" y2="40.5" />
          </g>
        </svg>
      );

    case 'storm':
      return (
        <svg
          width={size}
          height={size}
          viewBox="0 0 48 48"
          fill="none"
          aria-hidden="true"
          className="wx-glyph"
        >
          <defs>
            <linearGradient id={`${uid}-st-cl`} x1="0%" y1="0%" x2="0%" y2="100%">
              <stop offset="0%" stopColor="#94A3B8" />
              <stop offset="100%" stopColor="#475569" />
            </linearGradient>
          </defs>
          <path
            d="M13 29.5h22a7.5 7.5 0 0 0 1.4-14.85A10.5 10.5 0 0 0 16 12.3a8.4 8.4 0 0 0-3 17.2Z"
            fill={`url(#${uid}-st-cl)`}
          />
          <path
            d="M25.8 27.5l-5.2 8.2h4.2l-1.8 7.3 7.5-9.8h-4.4l2.1-5.7h-2.4Z"
            fill="#F59E0B"
          />
          <line x1="15.5" y1="34" x2="13.8" y2="38.5" stroke="#38BDF8" strokeWidth="2.1" strokeLinecap="round" />
          <line x1="34.5" y1="34" x2="32.8" y2="38.5" stroke="#38BDF8" strokeWidth="2.1" strokeLinecap="round" />
        </svg>
      );

    case 'snow':
      return (
        <svg
          width={size}
          height={size}
          viewBox="0 0 48 48"
          fill="none"
          aria-hidden="true"
          className="wx-glyph"
        >
          <defs>
            <linearGradient id={`${uid}-sn-cl`} x1="0%" y1="0%" x2="0%" y2="100%">
              <stop offset="0%" stopColor="#E2E8F0" />
              <stop offset="100%" stopColor="#94A3B8" />
            </linearGradient>
          </defs>
          <path
            d="M13 30h22a7.5 7.5 0 0 0 1.4-14.85A10.5 10.5 0 0 0 16 12.8a8.4 8.4 0 0 0-3 17.2Z"
            fill={`url(#${uid}-sn-cl)`}
          />
          <g fill="#BAE6FD">
            <circle cx="16.5" cy="36" r="2.1" />
            <circle cx="24" cy="39" r="2.1" />
            <circle cx="31.5" cy="36" r="2.1" />
            <circle cx="20.2" cy="41.5" r="1.4" opacity="0.7" />
            <circle cx="28" cy="41.5" r="1.4" opacity="0.7" />
          </g>
        </svg>
      );

    case 'night':
      return (
        <svg
          width={size}
          height={size}
          viewBox="0 0 48 48"
          fill="none"
          aria-hidden="true"
          className="wx-glyph"
        >
          <defs>
            <linearGradient id={`${uid}-nt`} x1="15%" y1="10%" x2="85%" y2="90%">
              <stop offset="0%" stopColor="#E0F2FE" />
              <stop offset="100%" stopColor="#60A5FA" />
            </linearGradient>
          </defs>
          <path
            d="M32.8 29.8A12.5 12.5 0 0 1 18.2 15.2a12.6 12.6 0 0 1 1.6-6.2A13.5 13.5 0 1 0 39 28.2a12.6 12.6 0 0 1-6.2 1.6Z"
            fill={`url(#${uid}-nt)`}
          />
          <circle cx="35" cy="13" r="1.5" fill="#93C5FD" />
          <circle cx="39.5" cy="19" r="1.1" fill="#BAE6FD" opacity="0.8" />
        </svg>
      );
  }
};

function uvLabel(uv: number): string {
  if (uv <= 2) return 'Faible';
  if (uv <= 5) return 'Modéré';
  if (uv <= 7) return 'Élevé';
  return 'Très élevé';
}

function buildSmoothCurvePath(pts: Array<{ x: number; y: number }>): string {
  if (pts.length === 0) return '';
  if (pts.length === 1) return `M ${pts[0].x.toFixed(1)} ${pts[0].y.toFixed(1)}`;
  let d = `M ${pts[0].x.toFixed(1)} ${pts[0].y.toFixed(1)}`;
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[Math.max(0, i - 1)];
    const p1 = pts[i];
    const p2 = pts[i + 1];
    const p3 = pts[Math.min(pts.length - 1, i + 2)];
    const cp1x = p1.x + (p2.x - p0.x) / 6;
    const cp1y = p1.y + (p2.y - p0.y) / 6;
    const cp2x = p2.x - (p3.x - p1.x) / 6;
    const cp2y = p2.y - (p3.y - p1.y) / 6;
    d += ` C ${cp1x.toFixed(1)} ${cp1y.toFixed(1)}, ${cp2x.toFixed(1)} ${cp2y.toFixed(1)}, ${p2.x.toFixed(1)} ${p2.y.toFixed(1)}`;
  }
  return d;
}

export const WeatherWidgetView: React.FC<WeatherWidgetViewProps> = ({ data }) => {
  const [selectedHourIdx, setSelectedHourIdx] = useState<number | null>(null);
  const uid = useMemo(
    () => `wx-${data.city.toLowerCase().replace(/[^a-z0-9]/g, '')}-${data.temp_c}`,
    [data.city, data.temp_c]
  );

  const normalizedMainIcon = normalizeIconKind(data.icon_kind);
  const isAmberAdvice =
    normalizedMainIcon === 'storm' ||
    normalizedMainIcon === 'rain' ||
    normalizedMainIcon === 'snow' ||
    data.uv_index >= 6 ||
    data.hourly.some((h) => h.precip_pct >= 60);

  // Compute hourly SVG curve coordinates
  const hourlyChart = useMemo(() => {
    const pts = data.hourly;
    if (pts.length === 0) return null;

    const width = 320;
    const height = 104;
    const padX = 24;
    const padTop = 26;
    const padBottom = 22;

    const temps = pts.map((h) => h.temp_c);
    const minT = Math.min(...temps);
    const maxT = Math.max(...temps);
    const span = Math.max(2, maxT - minT);

    const coords = pts.map((h, idx) => {
      const x = pts.length === 1 ? width / 2 : padX + (idx / (pts.length - 1)) * (width - padX * 2);
      const y = padTop + ((maxT - h.temp_c) / span) * (height - padTop - padBottom);
      return { x, y, item: h, idx };
    });

    const linePath = buildSmoothCurvePath(coords);
    const baseline = height - padBottom + 10;
    const areaPath =
      coords.length > 1
        ? `${linePath} L ${coords[coords.length - 1].x.toFixed(1)} ${baseline} L ${coords[0].x.toFixed(1)} ${baseline} Z`
        : '';

    return { width, height, coords, linePath, areaPath };
  }, [data.hourly]);

  // Compute global temperature bounds for proportional 5-day range bars
  const dailyBounds = useMemo(() => {
    if (data.daily.length === 0) return { min: 0, max: 20, span: 20 };
    const min = Math.min(...data.daily.map((d) => d.low_c));
    const max = Math.max(...data.daily.map((d) => d.high_c));
    return { min, max, span: Math.max(1, max - min) };
  }, [data.daily]);

  const activeHour =
    selectedHourIdx !== null && data.hourly[selectedHourIdx] ? data.hourly[selectedHourIdx] : null;

  return (
    <section className="wx-card" id="primitive-weather-widget" aria-label={`Météo à ${data.city}`}>
      {/* Hero current conditions */}
      <div className="wx-hero">
        <div className="wx-hero-left">
          <div className="wx-location-row">
            <span className="wx-city">{data.city}</span>
            {data.country && <span className="wx-country">{data.country}</span>}
          </div>
          <div className="wx-temp-row">
            <span className="wx-temp tabular-nums">{data.temp_c}°</span>
            <div className="wx-condition-stack">
              <span className="wx-condition">{data.condition}</span>
              <span className="wx-feels tabular-nums">Ressenti {data.feels_like_c}°</span>
            </div>
          </div>
        </div>
        <div className="wx-hero-icon" aria-hidden="true">
          <WeatherGlyph kind={data.icon_kind} size={58} uid={`${uid}-hero`} />
        </div>
      </div>

      {/* Key metric pills */}
      <div className="wx-metrics-row">
        <div className="wx-metric-pill">
          <Droplets size={13} className="wx-metric-icon wx-metric-icon--blue" />
          <span className="wx-metric-label">Humidité</span>
          <span className="wx-metric-val tabular-nums">{data.humidity_pct}%</span>
        </div>
        <div className="wx-metric-pill">
          <Wind size={13} className="wx-metric-icon wx-metric-icon--slate" />
          <span className="wx-metric-label">Vent</span>
          <span className="wx-metric-val tabular-nums">{data.wind_kmh} km/h</span>
        </div>
        <div className="wx-metric-pill">
          <Sun size={13} className="wx-metric-icon wx-metric-icon--amber" />
          <span className="wx-metric-label">UV</span>
          <span className="wx-metric-val tabular-nums">
            {data.uv_index} · {uvLabel(data.uv_index)}
          </span>
        </div>
      </div>

      {/* Interactive hourly SVG curve */}
      {hourlyChart && (
        <div className="wx-section">
          <div className="wx-section-head">
            <span className="wx-section-title">Évolution heure par heure</span>
            <span className="wx-hourly-readout tabular-nums">
              {activeHour
                ? `${activeHour.hour} · ${activeHour.temp_c}° · Pluie ${activeHour.precip_pct}%`
                : 'Touchez une heure'}
            </span>
          </div>

          <div className="wx-curve-wrap">
            <svg
              viewBox={`0 0 ${hourlyChart.width} ${hourlyChart.height}`}
              className="wx-curve-svg"
              role="img"
              aria-label="Courbe des températures horaires"
            >
              <defs>
                <linearGradient id={`${uid}-area`} x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor="#3B82F6" stopOpacity="0.34" />
                  <stop offset="100%" stopColor="#3B82F6" stopOpacity="0.0" />
                </linearGradient>
                <linearGradient id={`${uid}-stroke`} x1="0" y1="0" x2="1" y2="0">
                  <stop offset="0%" stopColor="#60A5FA" />
                  <stop offset="55%" stopColor="#3B82F6" />
                  <stop offset="100%" stopColor="#38BDF8" />
                </linearGradient>
              </defs>

              {hourlyChart.areaPath && (
                <path d={hourlyChart.areaPath} fill={`url(#${uid}-area)`} />
              )}
              <path
                d={hourlyChart.linePath}
                fill="none"
                stroke={`url(#${uid}-stroke)`}
                strokeWidth="2.4"
                strokeLinecap="round"
                strokeLinejoin="round"
              />

              {hourlyChart.coords.map(({ x, y, item, idx }) => {
                const isActive = selectedHourIdx === idx;
                const hasRain = item.precip_pct >= 25;
                return (
                  <g
                    key={`${item.hour}-${idx}`}
                    className="wx-curve-point"
                    onClick={() => {
                      tactileFeedback.playTap('light');
                      setSelectedHourIdx((prev) => (prev === idx ? null : idx));
                    }}
                    onMouseEnter={() => setSelectedHourIdx(idx)}
                  >
                    {isActive && (
                      <line
                        x1={x}
                        y1={y}
                        x2={x}
                        y2={hourlyChart.height - 14}
                        stroke="rgba(96, 165, 250, 0.35)"
                        strokeWidth="1"
                        strokeDasharray="2 3"
                      />
                    )}
                    <text
                      x={x}
                      y={y - 10}
                      textAnchor="middle"
                      className={`wx-svg-temp tabular-nums ${isActive ? 'is-active' : ''}`}
                    >
                      {item.temp_c}°
                    </text>
                    <circle
                      cx={x}
                      cy={y}
                      r={isActive ? 5 : 3.4}
                      fill={hasRain ? '#38BDF8' : '#F8FAFC'}
                      stroke="#0A0F1D"
                      strokeWidth="1.8"
                    />
                    {/* Invisible generous tap target */}
                    <rect
                      x={x - 18}
                      y={0}
                      width={36}
                      height={hourlyChart.height}
                      fill="transparent"
                    />
                  </g>
                );
              })}
            </svg>

            <div className="wx-hourly-axis">
              {data.hourly.map((h, idx) => {
                const isActive = selectedHourIdx === idx;
                return (
                  <button
                    key={`${h.hour}-${idx}`}
                    type="button"
                    className={`wx-hour-col ${isActive ? 'is-active' : ''}`}
                    onClick={() => {
                      tactileFeedback.playTap('light');
                      setSelectedHourIdx((prev) => (prev === idx ? null : idx));
                    }}
                  >
                    <span className="wx-hour-label tabular-nums">{h.hour}</span>
                    <span
                      className={`wx-hour-precip tabular-nums ${
                        h.precip_pct >= 30 ? 'wx-hour-precip--wet' : ''
                      }`}
                    >
                      <span
                        className="wx-precip-dot"
                        style={{ opacity: Math.max(0.2, h.precip_pct / 100) }}
                      />
                      {h.precip_pct}%
                    </span>
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      )}

      {/* Multi-day forecast with proportional temperature range bars */}
      {data.daily.length > 0 && (
        <div className="wx-section">
          <div className="wx-section-head">
            <span className="wx-section-title">Prévisions sur {data.daily.length} jours</span>
          </div>
          <div className="wx-daily-list">
            {data.daily.map((d, idx) => {
              const leftPct = ((d.low_c - dailyBounds.min) / dailyBounds.span) * 100;
              const widthPct = Math.max(
                10,
                ((d.high_c - d.low_c) / dailyBounds.span) * 100
              );
              const clampedWidth = Math.min(100 - leftPct, widthPct);
              const isWarm = d.high_c >= 22;
              const isCold = d.high_c <= 5;
              const barClass = isWarm
                ? 'wx-range-fill--warm'
                : isCold
                  ? 'wx-range-fill--cold'
                  : 'wx-range-fill--mild';

              return (
                <div className="wx-daily-row" key={`${d.day}-${idx}`}>
                  <span className="wx-daily-day">{d.day}</span>
                  <div className="wx-daily-icon-col">
                    <WeatherGlyph kind={d.icon_kind} size={22} uid={`${uid}-d-${idx}`} />
                    {d.precip_pct >= 20 ? (
                      <span className="wx-daily-precip tabular-nums">{d.precip_pct}%</span>
                    ) : (
                      <span className="wx-daily-precip wx-daily-precip--empty">—</span>
                    )}
                  </div>
                  <span className="wx-daily-low tabular-nums">{d.low_c}°</span>
                  <div className="wx-range-track" aria-hidden="true">
                    <div
                      className={`wx-range-fill ${barClass}`}
                      style={{
                        left: `${leftPct.toFixed(1)}%`,
                        width: `${clampedWidth.toFixed(1)}%`,
                      }}
                    />
                  </div>
                  <span className="wx-daily-high tabular-nums">{d.high_c}°</span>
                </div>
              );
            })}
          </div>
        </div>
      )}

      {/* Calm proactive advice callout */}
      {data.advice && (
        <div className={`wx-advice ${isAmberAdvice ? 'wx-advice--amber' : 'wx-advice--blue'}`}>
          <Sparkles size={14} className="wx-advice-icon" />
          <p className="wx-advice-text">{data.advice}</p>
        </div>
      )}
    </section>
  );
};
