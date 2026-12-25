import React from 'react';
import type { SpatialMiniMap } from '../../lib/types';

interface SpatialMiniMapViewProps {
  data: SpatialMiniMap;
}

const VIEW_W = 360;
const VIEW_H = 132;
const PAD_X = 30;
const PAD_Y = 22;

export const SpatialMiniMapView: React.FC<SpatialMiniMapViewProps> = ({ data }) => {
  // Fit bounding box tightly around all markers + route polyline (or center if none)
  const pointsLats = [
    ...data.route_polyline.map((p) => p.lat),
    ...data.markers.map((m) => m.lat),
  ];
  const pointsLngs = [
    ...data.route_polyline.map((p) => p.lng),
    ...data.markers.map((m) => m.lng),
  ];
  if (pointsLats.length === 0) {
    pointsLats.push(data.center_lat);
    pointsLngs.push(data.center_lng);
  }

  const rawMinLat = Math.min(...pointsLats);
  const rawMaxLat = Math.max(...pointsLats);
  const rawMinLng = Math.min(...pointsLngs);
  const rawMaxLng = Math.max(...pointsLngs);

  const rawLatSpan = rawMaxLat - rawMinLat;
  const rawLngSpan = rawMaxLng - rawMinLng;

  // Breathing margin around extreme points so every pin & label stays cleanly inside
  const latPad = Math.max(0.0008, rawLatSpan * 0.22);
  const lngPad = Math.max(0.0012, rawLngSpan * 0.22);

  const minLat = rawMinLat - latPad;
  const maxLat = rawMaxLat + latPad;
  const minLng = rawMinLng - lngPad;
  const maxLng = rawMaxLng + lngPad;

  const latSpan = Math.max(0.0016, maxLat - minLat);
  const lngSpan = Math.max(0.0024, maxLng - minLng);

  const project = (lat: number, lng: number): [number, number] => {
    const x = PAD_X + ((lng - minLng) / lngSpan) * (VIEW_W - PAD_X * 2);
    const y = VIEW_H - PAD_Y - ((lat - minLat) / latSpan) * (VIEW_H - PAD_Y * 2);
    return [
      Math.max(18, Math.min(VIEW_W - 18, x)),
      Math.max(18, Math.min(VIEW_H - 18, y)),
    ];
  };

  const polyPoints = data.route_polyline
    .map((pt) => project(pt.lat, pt.lng).join(','))
    .join(' ');

  // Compute collision-free dark pill label placements for all markers
  const placedLabels: Array<{ x: number; y: number; w: number; h: number }> = [];

  const markerLayouts = data.markers.map((m) => {
    const [mx, my] = project(m.lat, m.lng);
    const shortLabel = m.label.length > 17 ? `${m.label.slice(0, 16)}…` : m.label;
    const pillW = Math.min(126, Math.max(54, Math.round(shortLabel.length * 5.8 + 14)));
    const pillH = 18;

    const placeLeft = mx + 9 + pillW > VIEW_W - 8;
    const pillX = placeLeft
      ? Math.max(6, mx - 9 - pillW)
      : Math.min(VIEW_W - pillW - 6, mx + 9);

    const candidateOffsets = [-9, -29, 11, -46, 28];
    let pillY = Math.max(5, Math.min(VIEW_H - pillH - 5, my - 9));

    for (const dy of candidateOffsets) {
      const cy = Math.max(5, Math.min(VIEW_H - pillH - 5, my + dy));
      const overlaps = placedLabels.some(
        (b) =>
          pillX < b.x + b.w + 4 &&
          pillX + pillW + 4 > b.x &&
          cy < b.y + b.h + 3 &&
          cy + pillH + 3 > b.y
      );
      if (!overlaps) {
        pillY = cy;
        break;
      }
    }

    placedLabels.push({ x: pillX, y: pillY, w: pillW, h: pillH });
    return { marker: m, mx, my, shortLabel, pillX, pillY, pillW, pillH };
  });

  return (
    <div className="prim-minimap" id="primitive-spatial-minimap">
      <svg
        viewBox={`0 0 ${VIEW_W} ${VIEW_H}`}
        className="prim-minimap-svg"
        role="img"
        aria-label="Carte des lieux à proximité"
      >
        {/* Subtle OLED urban street vectors */}
        <path
          d="M 8 34 L 352 22 M 12 88 L 350 74 M 88 8 L 138 126 M 234 8 L 278 126"
          stroke="#18243A"
          strokeWidth="1.6"
          fill="none"
        />
        {polyPoints && (
          <polyline
            points={polyPoints}
            fill="none"
            stroke="#3B82F6"
            strokeWidth="2.8"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        )}

        {/* Draw pins first, then crisp dark pill labels on top so pins never obscure text */}
        {markerLayouts.map(({ marker, mx, my }) => (
          <g key={`pin-${marker.id}`}>
            <circle
              cx={mx}
              cy={my}
              r={marker.highlight ? 10 : 6.5}
              fill={marker.highlight ? 'rgba(16, 185, 129, 0.22)' : 'rgba(59, 130, 246, 0.16)'}
            />
            <circle
              cx={mx}
              cy={my}
              r={marker.highlight ? 5 : 3.8}
              fill={marker.highlight ? '#10B981' : '#3B82F6'}
              stroke="#0A0F1D"
              strokeWidth="1.6"
            />
          </g>
        ))}

        {markerLayouts.map(({ marker, shortLabel, pillX, pillY, pillW, pillH }) => (
          <g key={`label-${marker.id}`}>
            <rect
              x={pillX}
              y={pillY}
              width={pillW}
              height={pillH}
              rx="6"
              fill="#0A0F1D"
              fillOpacity="0.92"
              stroke={marker.highlight ? '#10B981' : '#26324D'}
              strokeOpacity={marker.highlight ? '0.65' : '1'}
              strokeWidth="1"
            />
            <text
              x={pillX + 7}
              y={pillY + 12}
              fill="#F8FAFC"
              fontSize="9.2"
              fontWeight="600"
              fontFamily="Inter, sans-serif"
            >
              {shortLabel}
            </text>
          </g>
        ))}
      </svg>

      {data.markers.length > 0 && (
        <div className="prim-minimap-legend">
          {data.markers.map((m) => (
            <span
              key={m.id}
              className={`badge tabular-nums ${m.highlight ? 'badge--finance' : 'badge--neutral'}`}
            >
              {m.label}
              {typeof m.eta_min === 'number' ? ` • ${m.eta_min} min` : ''}
              {m.price_label ? ` • ${m.price_label}` : ''}
            </span>
          ))}
        </div>
      )}
    </div>
  );
};
