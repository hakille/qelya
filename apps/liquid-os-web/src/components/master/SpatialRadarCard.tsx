import React, { useMemo, useState } from 'react';
import {
  ArrowUpRight,
  Clock,
  Footprints,
  Home,
  MapPin,
  ShoppingBag,
  Train,
  Utensils,
  X,
} from 'lucide-react';
import type { RadarMerchant, SpatialRadarData } from '../../lib/types';

export interface SpatialRadarCardProps {
  data: SpatialRadarData;
  onTriggerIntent?: (command: string) => void;
  onSelectMerchant?: (merchant: RadarMerchant) => void;
}

type PlaceFilter = 'all' | 'food' | 'transit' | 'shops';

const FILTER_TABS: Array<{ id: PlaceFilter; label: string }> = [
  { id: 'all', label: 'Tout' },
  { id: 'food', label: 'Manger' },
  { id: 'transit', label: 'Transports' },
  { id: 'shops', label: 'Boutiques' },
];

const RADAR_W = 380;
const RADAR_H = 205;

interface EnrichedPlace {
  uid: string;
  merchant: RadarMerchant;
  filterBucket: Exclude<PlaceFilter, 'all'>;
  displayCategory: string;
  waitLabel: string;
  waitTone: 'finance' | 'alert';
  intentCommand: string;
}

function classifyMerchant(m: RadarMerchant, index: number): EnrichedPlace {
  const rawCat = m.category.toLowerCase();
  const rawName = m.name.toLowerCase();
  const combined = `${rawCat} ${rawName}`;

  let filterBucket: Exclude<PlaceFilter, 'all'> = 'food';
  let displayCategory = m.category;
  let intentCommand = 'resto 15e 5min';
  let waitLabel = 'Attente ~4 min';
  let waitTone: 'finance' | 'alert' = 'finance';

  if (
    combined.includes('mobilit') ||
    combined.includes('transit') ||
    combined.includes('métro') ||
    combined.includes('metro') ||
    combined.includes('rer') ||
    combined.includes('gare') ||
    combined.includes('saint-paul')
  ) {
    filterBucket = 'transit';
    displayCategory = 'Transports';
    intentCommand = 'gare lyon 18h';
    waitLabel = 'Prochain dans 3 min';
    waitTone = 'finance';
  } else if (
    combined.includes('fnac') ||
    combined.includes('tech') ||
    combined.includes('audio') ||
    combined.includes('boutique') ||
    combined.includes('retail') ||
    combined.includes('shop')
  ) {
    filterBucket = 'shops';
    displayCategory = rawCat === 'retail' ? 'Boutique' : m.category;
    intentCommand = 'comparer casque 349';
    waitLabel = 'En stock • 0 min';
    waitTone = 'finance';
  } else if (combined.includes('poil') || combined.includes('boulangerie') || combined.includes('artisan')) {
    filterBucket = 'shops';
    displayCategory = 'Boulangerie';
    intentCommand = 'payer 12.50 boulangerie';
    waitLabel = 'Attente ~3 min';
    waitTone = 'finance';
  } else {
    filterBucket = 'food';
    displayCategory = rawCat === 'dining' ? 'Restauration' : m.category;
    intentCommand = 'resto 15e 5min';
    waitLabel = index % 2 === 0 ? 'Attente ~4 min' : 'Attente ~7 min';
    waitTone = index % 2 === 0 ? 'finance' : 'alert';
  }

  return {
    uid: `${m.service_id}::${m.name}::${index}`,
    merchant: m,
    filterBucket,
    displayCategory,
    waitLabel,
    waitTone,
    intentCommand,
  };
}

function getLineAccent(line: string): { bg: string; color: string; border: string } {
  const upper = line.toUpperCase();
  if (upper.includes('RER A')) {
    return {
      bg: 'rgba(245, 158, 11, 0.16)',
      color: '#FBBF24',
      border: 'rgba(245, 158, 11, 0.38)',
    };
  }
  if (upper.includes('1')) {
    return {
      bg: 'rgba(245, 158, 11, 0.14)',
      color: '#FCD34D',
      border: 'rgba(245, 158, 11, 0.3)',
    };
  }
  return {
    bg: 'rgba(59, 130, 246, 0.15)',
    color: '#60A5FA',
    border: 'rgba(59, 130, 246, 0.34)',
  };
}

function formatTransitStatus(status: string): { label: string; isAlert: boolean } {
  const lower = status.toLowerCase();
  if (lower.includes('retard') || lower.includes('disrupt') || lower.includes('perturb')) {
    return {
      label: lower.includes('retard') ? status : 'Retard +12 min',
      isAlert: true,
    };
  }
  return {
    label: 'Fluide',
    isAlert: false,
  };
}

export const SpatialRadarCard: React.FC<SpatialRadarCardProps> = ({
  data,
  onTriggerIntent,
  onSelectMerchant,
}) => {
  const [activeFilter, setActiveFilter] = useState<PlaceFilter>('all');
  const [selectedUid, setSelectedUid] = useState<string | null>(null);

  const enrichedPlaces = useMemo<EnrichedPlace[]>(() => {
    const base = data.merchants.map((m, idx) => classifyMerchant(m, idx));

    // Ensure "Transports" filter always has clickable station pins on the map even if backend only seeded food/shops
    const hasTransitMerchant = base.some((p) => p.filterBucket === 'transit');
    if (!hasTransitMerchant && data.transit_nearby.length > 0) {
      const stationOffsets: Array<[number, number]> = [
        [-0.0014, 0.0022],
        [0.0011, -0.0044],
        [0.0021, 0.0034],
      ];
      data.transit_nearby.slice(0, 2).forEach((tr, idx) => {
        const [dLat, dLng] = stationOffsets[idx] ?? [0.001, 0.001];
        const isAlert = formatTransitStatus(tr.status).isAlert;
        base.push({
          uid: `transit-pin-${tr.line}-${idx}`,
          merchant: {
            service_id: `transit-${idx}`,
            name: `${tr.line} • ${tr.station}`,
            category: 'Transports',
            walk_min: Math.max(2, Math.min(6, tr.eta_min)),
            lat: data.center_lat + dLat,
            lng: data.center_lng + dLng,
            price_hint: '2,15 €',
          },
          filterBucket: 'transit',
          displayCategory: 'Station',
          waitLabel: isAlert ? 'Retard +12 min' : `Dans ${tr.eta_min} min`,
          waitTone: isAlert ? 'alert' : 'finance',
          intentCommand: 'gare lyon 18h',
        });
      });
    }

    return base;
  }, [data.center_lat, data.center_lng, data.merchants, data.transit_nearby]);

  const filteredPlaces = useMemo(() => {
    if (activeFilter === 'all') {
      // Keep the map clean in "Tout" by showing real merchants (or all if <= 4)
      return enrichedPlaces.filter((p) => !p.uid.startsWith('transit-pin-') || data.merchants.length < 3);
    }
    return enrichedPlaces.filter((p) => p.filterBucket === activeFilter);
  }, [activeFilter, enrichedPlaces, data.merchants.length]);

  const selectedPlace = useMemo(() => {
    if (!selectedUid) return null;
    return filteredPlaces.find((p) => p.uid === selectedUid) ?? null;
  }, [filteredPlaces, selectedUid]);

  // Auto-fit bounding box around user center, return route, and visible places
  const { centerX, centerY, routePathD, markerLayouts } = useMemo(() => {
    const visibleMerchants = filteredPlaces.map((p) => p.merchant);
    const allLats = [
      data.center_lat,
      ...data.return_route.points.map(([lat]) => lat),
      ...visibleMerchants.map((m) => m.lat),
    ];
    const allLngs = [
      data.center_lng,
      ...data.return_route.points.map(([, lng]) => lng),
      ...visibleMerchants.map((m) => m.lng),
    ];

    const rawMinLat = Math.min(...allLats);
    const rawMaxLat = Math.max(...allLats);
    const rawMinLng = Math.min(...allLngs);
    const rawMaxLng = Math.max(...allLngs);

    const latPad = Math.max(0.0022, (rawMaxLat - rawMinLat) * 0.24);
    const lngPad = Math.max(0.0032, (rawMaxLng - rawMinLng) * 0.24);

    const minLat = rawMinLat - latPad;
    const maxLat = rawMaxLat + latPad;
    const minLng = rawMinLng - lngPad;
    const maxLng = rawMaxLng + lngPad;

    const latSpan = Math.max(0.004, maxLat - minLat);
    const lngSpan = Math.max(0.006, maxLng - minLng);

    const project = (lat: number, lng: number): [number, number] => {
      const x = 28 + ((lng - minLng) / lngSpan) * (RADAR_W - 56);
      const y = 164 - ((lat - minLat) / latSpan) * 136;
      return [Math.max(22, Math.min(RADAR_W - 22, x)), Math.max(22, Math.min(168, y))];
    };

    const [cx, cy] = project(data.center_lat, data.center_lng);

    // Smooth curved return route SVG path
    const projectedRoute = data.return_route.points.map(([lat, lng]) => project(lat, lng));
    let pathD = '';
    if (projectedRoute.length >= 2) {
      pathD = `M ${projectedRoute[0][0].toFixed(1)} ${projectedRoute[0][1].toFixed(1)}`;
      for (let i = 1; i < projectedRoute.length; i++) {
        const [px, py] = projectedRoute[i - 1];
        const [nx, ny] = projectedRoute[i];
        const midX = ((px + nx) / 2).toFixed(1);
        const midY = ((py + ny) / 2).toFixed(1);
        pathD += ` Q ${px.toFixed(1)} ${py.toFixed(1)}, ${midX} ${midY}`;
      }
      const last = projectedRoute[projectedRoute.length - 1];
      pathD += ` L ${last[0].toFixed(1)} ${last[1].toFixed(1)}`;
    }

    // Collision-free pill-backed marker layout
    const placedBoxes: Array<{ x: number; y: number; w: number; h: number }> = [
      { x: cx - 18, y: cy - 18, w: 36, h: 36 },
    ];

    const layouts = filteredPlaces.map((place) => {
      const [mx, my] = project(place.merchant.lat, place.merchant.lng);
      const shortName =
        place.merchant.name.length > 17
          ? `${place.merchant.name.slice(0, 16)}…`
          : place.merchant.name;
      const pillW = Math.min(130, Math.max(66, Math.round(shortName.length * 6.0 + 18)));
      const pillH = 21;

      const flipLeft = mx + 10 + pillW > RADAR_W - 8;
      const pillX = flipLeft
        ? Math.max(8, mx - 10 - pillW)
        : Math.min(RADAR_W - pillW - 8, mx + 10);

      const candidateOffsets = [-11, -35, 13, -58, 35, -78];
      let pillY = Math.max(8, Math.min(168 - pillH, my - 11));

      for (const dy of candidateOffsets) {
        const cyTest = Math.max(8, Math.min(168 - pillH, my + dy));
        const collides = placedBoxes.some(
          (b) =>
            pillX < b.x + b.w + 5 &&
            pillX + pillW + 5 > b.x &&
            cyTest < b.y + b.h + 5 &&
            cyTest + pillH + 5 > b.y
        );
        if (!collides) {
          pillY = cyTest;
          break;
        }
      }

      placedBoxes.push({ x: pillX, y: pillY, w: pillW, h: pillH });
      return { place, mx, my, shortName, pillX, pillY, pillW, pillH };
    });

    return { centerX: cx, centerY: cy, routePathD: pathD, markerLayouts: layouts };
  }, [data.center_lat, data.center_lng, data.return_route.points, filteredPlaces]);

  const openPlaceCard = (place: EnrichedPlace) => {
    if (onTriggerIntent) {
      onTriggerIntent(place.intentCommand);
    } else if (onSelectMerchant) {
      onSelectMerchant(place.merchant);
    }
  };

  const openReturnHomeCard = () => {
    if (onTriggerIntent) {
      onTriggerIntent('gare lyon 18h');
    } else if (onSelectMerchant && data.merchants[0]) {
      onSelectMerchant(data.merchants[0]);
    }
  };

  return (
    <article className="master-card" aria-label="Autour de vous" id="master-card-spatial">
      <div className="master-card-scroll">
        {/* Clean Consumer Header */}
        <div className="master-card-top" style={{ alignItems: 'center' }}>
          <div>
            <h2 className="master-card-title" style={{ marginTop: 0, fontSize: 20, letterSpacing: '-0.025em' }}>
              Autour de vous
            </h2>
            <div
              style={{
                display: 'inline-flex',
                alignItems: 'center',
                gap: 5,
                marginTop: 4,
                fontSize: 12,
                color: '#94A3B8',
                fontWeight: 500,
              }}
            >
              <MapPin size={12} color="#10B981" />
              <span>Paris • Marais</span>
            </div>
          </div>

          <button
            type="button"
            id="btn-return-home"
            onClick={openReturnHomeCard}
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              gap: 6,
              height: 32,
              padding: '0 12px',
              borderRadius: 999,
              background: 'rgba(59, 130, 246, 0.16)',
              border: '1px solid rgba(59, 130, 246, 0.42)',
              color: '#60A5FA',
              fontSize: 11.5,
              fontWeight: 600,
              cursor: 'pointer',
              flexShrink: 0,
              transition: 'all 140ms ease',
            }}
          >
            <Home size={12} />
            <span>Rentrer chez moi</span>
          </button>
        </div>

        {/* Category Filter Pills */}
        <div
          className="radar-filter-pills"
          role="tablist"
          aria-label="Filtrer les lieux autour"
          style={{
            display: 'flex',
            alignItems: 'center',
            gap: 6,
            overflowX: 'auto',
            scrollbarWidth: 'none',
          }}
        >
          {FILTER_TABS.map((tab) => {
            const active = activeFilter === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                id={`radar-filter-${tab.id}`}
                role="tab"
                aria-selected={active}
                onClick={() => {
                  setActiveFilter(tab.id);
                  setSelectedUid(null);
                }}
                style={{
                  height: 30,
                  padding: '0 13px',
                  borderRadius: 999,
                  fontSize: 12,
                  fontWeight: 600,
                  whiteSpace: 'nowrap',
                  cursor: 'pointer',
                  background: active ? '#3B82F6' : '#101727',
                  border: `1px solid ${active ? '#3B82F6' : '#26324D'}`,
                  color: active ? '#F8FAFC' : '#94A3B8',
                  transition: 'all 140ms ease',
                }}
              >
                {tab.label}
              </button>
            );
          })}
        </div>

        {/* Rich Interactive Dark OLED Vector Neighborhood Map */}
        <div
          className="radar-map-stage radar-map-frame"
          style={{
            position: 'relative',
            borderRadius: 18,
            overflow: 'hidden',
            border: '1px solid #26324D',
            background: '#09101E',
            minHeight: 205,
            aspectRatio: '380 / 205',
          }}
        >
          <svg
            viewBox={`0 0 ${RADAR_W} ${RADAR_H}`}
            className="radar-map-svg"
            role="img"
            aria-label="Carte du quartier Paris Marais"
            style={{ width: '100%', height: '100%', display: 'block' }}
          >
            <defs>
              <radialGradient id="userBeaconGlow" cx="50%" cy="50%" r="50%">
                <stop offset="0%" stopColor="#10B981" stopOpacity="0.32" />
                <stop offset="100%" stopColor="#10B981" stopOpacity="0" />
              </radialGradient>
              <linearGradient id="seineGrad" x1="0%" y1="0%" x2="100%" y2="0%">
                <stop offset="0%" stopColor="#0E203C" />
                <stop offset="50%" stopColor="#152E54" />
                <stop offset="100%" stopColor="#0F2342" />
              </linearGradient>
              <linearGradient id="routeGlowGrad" x1="0%" y1="0%" x2="100%" y2="100%">
                <stop offset="0%" stopColor="#10B981" />
                <stop offset="100%" stopColor="#3B82F6" />
              </linearGradient>
            </defs>

            {/* Subtle Urban Architectural Blocks (Paris Marais) */}
            <g fill="#0E172A" opacity="0.92">
              <polygon points="18,16 88,12 104,54 28,60" />
              <polygon points="104,10 198,8 206,48 118,52" />
              <polygon points="218,10 318,16 306,56 222,48" />
              <polygon points="24,74 114,68 124,112 34,118" />
              <polygon points="132,66 226,60 236,104 140,110" />
              <polygon points="246,62 344,56 356,98 254,104" />
              <polygon points="36,130 132,124 142,162 44,166" />
              <polygon points="154,122 252,116 264,156 162,162" />
              <polygon points="274,114 364,108 370,150 282,154" />
            </g>

            {/* Primary & Secondary Marais Street Geometry */}
            <path
              d="M 10 66 L 372 48 M 6 122 L 374 106 M 96 6 L 146 176 M 208 6 L 266 174 M 316 8 L 366 158"
              fill="none"
              stroke="#1A2945"
              strokeWidth="2.6"
              strokeLinecap="round"
            />
            <path
              d="M 48 14 L 78 168 M 156 12 L 194 170 M 266 10 L 314 166 M 14 94 L 368 78 M 20 152 L 366 142"
              fill="none"
              stroke="#132038"
              strokeWidth="1.25"
            />

            {/* Subtle Seine River Band at Bottom */}
            <path
              d="M -12 192 Q 96 172, 198 186 T 394 174"
              fill="none"
              stroke="url(#seineGrad)"
              strokeWidth="24"
              strokeLinecap="round"
            />
            <path
              d="M -12 192 Q 96 172, 198 186 T 394 174"
              fill="none"
              stroke="rgba(59, 130, 246, 0.16)"
              strokeWidth="1.2"
            />
            <text
              x="294"
              y="188"
              fill="#3B547A"
              fontSize="7.5"
              fontWeight="700"
              letterSpacing="0.16em"
              fontFamily="Inter, sans-serif"
            >
              LA SEINE
            </text>

            {/* Animated Glowing Return-Route Curve */}
            {routePathD && (
              <g>
                <path
                  d={routePathD}
                  fill="none"
                  stroke="rgba(59, 130, 246, 0.24)"
                  strokeWidth="8"
                  strokeLinecap="round"
                />
                <path
                  d={routePathD}
                  fill="none"
                  stroke="url(#routeGlowGrad)"
                  strokeWidth="2.8"
                  strokeLinecap="round"
                  strokeDasharray="6 5"
                >
                  <animate
                    attributeName="stroke-dashoffset"
                    from="22"
                    to="0"
                    dur="1.8s"
                    repeatCount="indefinite"
                  />
                </path>
              </g>
            )}

            {/* Pulsing Emerald User Beacon */}
            <circle cx={centerX} cy={centerY} r="28" fill="url(#userBeaconGlow)" />
            <circle
              cx={centerX}
              cy={centerY}
              r="14"
              fill="none"
              stroke="#10B981"
              strokeWidth="1.4"
              className="radar-pulse-ring"
            />
            <circle
              cx={centerX}
              cy={centerY}
              r="14"
              fill="none"
              stroke="#10B981"
              strokeWidth="1.2"
              className="radar-pulse-ring radar-pulse-ring--delayed"
            />
            <circle
              cx={centerX}
              cy={centerY}
              r="5.8"
              fill="#10B981"
              stroke="#F8FAFC"
              strokeWidth="2"
            />

            {/* Clickable Marker Pins */}
            {markerLayouts.map(({ place, mx, my }) => {
              const isSelected = selectedPlace?.uid === place.uid;
              const pinColor =
                isSelected
                  ? '#3B82F6'
                  : place.filterBucket === 'transit'
                  ? '#F59E0B'
                  : '#3B82F6';
              return (
                <g
                  key={`pin-${place.uid}`}
                  className="radar-pin-group"
                  onClick={() => setSelectedUid((prev) => (prev === place.uid ? null : place.uid))}
                >
                  <circle
                    cx={mx}
                    cy={my}
                    r={isSelected ? 14 : 11}
                    fill={isSelected ? 'rgba(59, 130, 246, 0.28)' : 'rgba(59, 130, 246, 0.14)'}
                  />
                  <circle
                    cx={mx}
                    cy={my}
                    r={isSelected ? 6 : 4.8}
                    fill={pinColor}
                    stroke="#F8FAFC"
                    strokeWidth={isSelected ? 2 : 1.5}
                  />
                </g>
              );
            })}

            {/* Collision-Free Pill-Backed Marker Labels */}
            {markerLayouts.map(({ place, shortName, pillX, pillY, pillW, pillH }) => {
              const isSelected = selectedPlace?.uid === place.uid;
              return (
                <g
                  key={`label-${place.uid}`}
                  className="radar-pin-group"
                  onClick={() => setSelectedUid((prev) => (prev === place.uid ? null : place.uid))}
                >
                  <rect
                    x={pillX}
                    y={pillY}
                    width={pillW}
                    height={pillH}
                    rx="7"
                    fill={isSelected ? '#17284A' : '#0A0F1D'}
                    fillOpacity={isSelected ? '0.98' : '0.92'}
                    stroke={isSelected ? '#3B82F6' : '#26324D'}
                    strokeWidth={isSelected ? '1.3' : '1'}
                  />
                  <text
                    x={pillX + 8}
                    y={pillY + 13.5}
                    fill="#F8FAFC"
                    fontSize="9.3"
                    fontWeight="600"
                    fontFamily="Inter, sans-serif"
                  >
                    {shortName}
                  </text>
                </g>
              );
            })}
          </svg>

          {/* Subtle Return Route Status Chip when no place preview is open */}
          {!selectedPlace && (
            <button
              type="button"
              onClick={openReturnHomeCard}
              className="radar-overlay-chip"
              style={{
                cursor: 'pointer',
                textAlign: 'left',
              }}
            >
              <div style={{ display: 'flex', alignItems: 'center', gap: 6, color: '#F8FAFC', minWidth: 0 }}>
                <Home size={13} color="#3B82F6" />
                <span
                  style={{
                    fontWeight: 600,
                    fontSize: 11.5,
                    whiteSpace: 'nowrap',
                    overflow: 'hidden',
                    textOverflow: 'ellipsis',
                  }}
                >
                  {data.return_route.destination}
                </span>
              </div>
              <span className="badge badge--action tabular-nums" style={{ flexShrink: 0 }}>
                {data.return_route.eta_min} min • {data.return_route.mode}
              </span>
            </button>
          )}
        </div>

        {/* Interactive Floating Place Preview Card (pops cleanly beneath map when any marker is selected) */}
        {selectedPlace && (
          <div
            id="radar-place-preview-card"
            className="radar-place-floating-card"
            role="region"
            aria-label={`Aperçu ${selectedPlace.merchant.name}`}
            style={{
              marginTop: -6,
              padding: 14,
              borderRadius: 16,
              background: '#1A243A',
              border: '1px solid rgba(59, 130, 246, 0.44)',
              boxShadow: '0 14px 32px rgba(2, 6, 18, 0.62)',
              display: 'flex',
              flexDirection: 'column',
              gap: 10,
            }}
          >
            <div style={{ display: 'flex', alignItems: 'flex-start', justifyContent: 'space-between', gap: 10 }}>
              <div style={{ minWidth: 0 }}>
                <div style={{ fontSize: 15, fontWeight: 700, color: '#F8FAFC', letterSpacing: '-0.015em' }}>
                  {selectedPlace.merchant.name}
                </div>
                <div
                  style={{
                    marginTop: 3,
                    display: 'flex',
                    alignItems: 'center',
                    flexWrap: 'wrap',
                    gap: 8,
                    fontSize: 12,
                    color: '#94A3B8',
                  }}
                >
                  <span>{selectedPlace.displayCategory}</span>
                  <span>•</span>
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                    <Footprints size={12} color="#10B981" />
                    <span className="tabular-nums">{selectedPlace.merchant.walk_min} min à pied</span>
                  </span>
                </div>
              </div>

              <button
                type="button"
                aria-label="Fermer l’aperçu"
                onClick={() => setSelectedUid(null)}
                style={{
                  width: 26,
                  height: 26,
                  borderRadius: 999,
                  background: '#0A0F1D',
                  border: '1px solid #26324D',
                  color: '#94A3B8',
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  cursor: 'pointer',
                  flexShrink: 0,
                }}
              >
                <X size={13} />
              </button>
            </div>

            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                gap: 8,
                flexWrap: 'wrap',
              }}
            >
              <div style={{ display: 'flex', alignItems: 'center', gap: 7, flexWrap: 'wrap' }}>
                <span
                  className="tabular-nums"
                  style={{
                    display: 'inline-flex',
                    alignItems: 'center',
                    height: 24,
                    padding: '0 9px',
                    borderRadius: 999,
                    background: '#0A0F1D',
                    border: '1px solid #26324D',
                    color: '#F8FAFC',
                    fontSize: 11.5,
                    fontWeight: 600,
                  }}
                >
                  {selectedPlace.merchant.price_hint}
                </span>

                <span
                  style={{
                    display: 'inline-flex',
                    alignItems: 'center',
                    gap: 4,
                    height: 24,
                    padding: '0 9px',
                    borderRadius: 999,
                    background:
                      selectedPlace.waitTone === 'alert'
                        ? 'rgba(245, 158, 11, 0.14)'
                        : 'rgba(16, 185, 129, 0.14)',
                    border: `1px solid ${
                      selectedPlace.waitTone === 'alert'
                        ? 'rgba(245, 158, 11, 0.36)'
                        : 'rgba(16, 185, 129, 0.36)'
                    }`,
                    color: selectedPlace.waitTone === 'alert' ? '#F59E0B' : '#10B981',
                    fontSize: 11,
                    fontWeight: 600,
                  }}
                >
                  <Clock size={11} />
                  {selectedPlace.waitLabel}
                </span>
              </div>

              <button
                type="button"
                id="btn-open-selected-place-card"
                onClick={() => openPlaceCard(selectedPlace)}
                style={{
                  display: 'inline-flex',
                  alignItems: 'center',
                  gap: 5,
                  height: 32,
                  padding: '0 13px',
                  borderRadius: 999,
                  background: '#3B82F6',
                  color: '#F8FAFC',
                  fontSize: 12,
                  fontWeight: 600,
                  border: 'none',
                  cursor: 'pointer',
                  flexShrink: 0,
                }}
              >
                <span>Ouvrir la carte</span>
                <ArrowUpRight size={13} />
              </button>
            </div>
          </div>
        )}

        {/* Live Transit Strip */}
        <section aria-label="Transports en direct">
          <div className="section-heading" style={{ marginBottom: 8 }}>
            <span>Transports en direct</span>
            <Train size={13} />
          </div>
          <div className="transit-grid">
            {data.transit_nearby.map((tr) => {
              const statusInfo = formatTransitStatus(tr.status);
              const badgeStyle = getLineAccent(tr.line);
              return (
                <button
                  key={`${tr.line}-${tr.station}`}
                  type="button"
                  onClick={() => openReturnHomeCard()}
                  className="transit-row"
                  style={{
                    width: '100%',
                    textAlign: 'left',
                    cursor: 'pointer',
                    transition: 'border-color 140ms ease, background 140ms ease',
                  }}
                >
                  <div style={{ display: 'flex', alignItems: 'center', gap: 10, minWidth: 0 }}>
                    <span
                      className="transit-line-badge tabular-nums"
                      style={{
                        background: badgeStyle.bg,
                        color: badgeStyle.color,
                        borderColor: badgeStyle.border,
                        flexShrink: 0,
                      }}
                    >
                      {tr.line}
                    </span>
                    <div style={{ minWidth: 0 }}>
                      <div
                        style={{
                          fontSize: 13,
                          fontWeight: 600,
                          color: '#F8FAFC',
                          whiteSpace: 'nowrap',
                          overflow: 'hidden',
                          textOverflow: 'ellipsis',
                        }}
                      >
                        {tr.station}
                      </div>
                      <div
                        style={{
                          marginTop: 2,
                          display: 'inline-flex',
                          alignItems: 'center',
                          gap: 5,
                          fontSize: 11,
                          fontWeight: 600,
                          color: statusInfo.isAlert ? '#F59E0B' : '#10B981',
                        }}
                      >
                        <span
                          style={{
                            width: 6,
                            height: 6,
                            borderRadius: 999,
                            background: statusInfo.isAlert ? '#F59E0B' : '#10B981',
                          }}
                        />
                        {statusInfo.label}
                      </div>
                    </div>
                  </div>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexShrink: 0 }}>
                    <span className="mono tabular-nums" style={{ fontSize: 13, fontWeight: 600, color: '#F8FAFC' }}>
                      {tr.eta_min} min
                    </span>
                    <ArrowUpRight size={13} color="#64748B" />
                  </div>
                </button>
              );
            })}
          </div>
        </section>

        {/* Filtered Places List */}
        <section aria-label="Lieux à portée">
          <div className="section-heading" style={{ marginBottom: 8 }}>
            <span>À quelques pas</span>
            <span style={{ fontSize: 11, color: '#64748B' }}>
              {filteredPlaces.length} {filteredPlaces.length > 1 ? 'lieux' : 'lieu'}
            </span>
          </div>

          {filteredPlaces.length === 0 ? (
            <div
              style={{
                padding: '14px 12px',
                borderRadius: 12,
                background: '#101727',
                border: '1px solid rgba(38, 50, 77, 0.6)',
                fontSize: 12,
                color: '#94A3B8',
                textAlign: 'center',
              }}
            >
              Aucun lieu dans cette catégorie à proximité immédiate.
            </div>
          ) : (
            <div className="merchant-chips-grid">
              {filteredPlaces.map((place) => {
                const isSelected = selectedPlace?.uid === place.uid;
                const Icon =
                  place.filterBucket === 'transit'
                    ? Train
                    : place.filterBucket === 'shops'
                    ? ShoppingBag
                    : Utensils;
                return (
                  <button
                    key={place.uid}
                    type="button"
                    id={`radar-merchant-${place.merchant.service_id}`}
                    className="merchant-pin-card"
                    onClick={() => setSelectedUid(place.uid)}
                    style={{
                      cursor: 'pointer',
                      borderColor: isSelected ? 'rgba(59, 130, 246, 0.55)' : undefined,
                      background: isSelected ? '#1A243A' : undefined,
                    }}
                  >
                    <div
                      style={{
                        display: 'flex',
                        alignItems: 'center',
                        justifyContent: 'space-between',
                        gap: 6,
                      }}
                    >
                      <span
                        style={{
                          fontSize: 12.5,
                          fontWeight: 600,
                          color: '#F8FAFC',
                          whiteSpace: 'nowrap',
                          overflow: 'hidden',
                          textOverflow: 'ellipsis',
                        }}
                      >
                        {place.merchant.name}
                      </span>
                      <Icon size={12} color={isSelected ? '#3B82F6' : '#64748B'} style={{ flexShrink: 0 }} />
                    </div>
                    <div style={{ fontSize: 11, color: '#94A3B8' }}>{place.displayCategory}</div>
                    <div
                      className="tabular-nums"
                      style={{
                        marginTop: 4,
                        display: 'flex',
                        alignItems: 'center',
                        justifyContent: 'space-between',
                        fontSize: 11,
                        color: '#10B981',
                        fontWeight: 600,
                      }}
                    >
                      <span>{place.merchant.walk_min} min</span>
                      <span>{place.merchant.price_hint}</span>
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </section>
      </div>
    </article>
  );
};
