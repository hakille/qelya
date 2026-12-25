import React, { useId } from 'react';

interface QelyaMarkProps {
  size?: number;
  className?: string;
}

/**
 * Concept A — Qelya folded-card geometric emblem.
 * Two overlapping planes folding into a luminous Signal Blue (#3B82F6) -> Trust Emerald (#10B981) horizon.
 */
export const QelyaMark: React.FC<QelyaMarkProps> = ({ size = 18, className }) => {
  const uid = useId().replace(/:/g, '');
  const backGradId = `qelya-back-${uid}`;
  const frontGradId = `qelya-front-${uid}`;

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className={className}
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={backGradId} x1="4" y1="6" x2="26" y2="26" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#1E3A5F" />
          <stop offset="100%" stopColor="#3B82F6" stopOpacity="0.65" />
        </linearGradient>
        <linearGradient id={frontGradId} x1="5" y1="11" x2="28" y2="25" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#3B82F6" />
          <stop offset="58%" stopColor="#25A3C7" />
          <stop offset="100%" stopColor="#10B981" />
        </linearGradient>
      </defs>

      {/* Rear folded card plane */}
      <path
        d="M5.5 11.2C5.5 9.43 6.93 8 8.7 8H21.2C22.4 8 23.48 8.67 24.02 9.74L26.5 14.6L11.2 19.5L5.5 16.2V11.2Z"
        fill={`url(#${backGradId})`}
        stroke="#60A5FA"
        strokeOpacity="0.45"
        strokeWidth="1"
      />

      {/* Luminous front folded plane (Signal Blue -> Trust Emerald) */}
      <path
        d="M5.5 16.2L15.4 11.4C16.25 10.99 17.24 11.02 18.06 11.48L26.5 16.2V21.2C26.5 22.97 25.07 24.4 23.3 24.4H8.7C6.93 24.4 5.5 22.97 5.5 21.2V16.2Z"
        fill={`url(#${frontGradId})`}
      />

      {/* Specular horizon fold crease */}
      <path
        d="M6.4 16.25L15.55 11.82C16.3 11.46 17.18 11.49 17.9 11.89L25.6 16.22"
        stroke="#F8FAFC"
        strokeOpacity="0.82"
        strokeWidth="1.25"
        strokeLinecap="round"
        strokeLinejoin="round"
      />

      {/* Precision emerald settlement dot */}
      <circle cx="22.1" cy="20.4" r="1.65" fill="#F8FAFC" fillOpacity="0.95" />
    </svg>
  );
};
