import React, { useMemo, useState } from 'react';
import { Check, Copy, ExternalLink, Nfc } from 'lucide-react';
import { formatMinorCurrency, generateQrMatrix } from '../../lib/format';
import type { QrPayBadge } from '../../lib/types';

interface QrPayBadgeViewProps {
  data: QrPayBadge;
}

export const QrPayBadgeView: React.FC<QrPayBadgeViewProps> = ({ data }) => {
  const [copied, setCopied] = useState(false);
  const matrix = useMemo(() => generateQrMatrix(data.payload || data.label), [data.payload, data.label]);

  const handleCopy = () => {
    const text = data.share_url ? `${window.location.origin}${data.share_url}` : data.payload;
    void navigator.clipboard?.writeText(text).catch(() => {});
    setCopied(true);
    setTimeout(() => setCopied(false), 1600);
  };

  return (
    <div className="prim-qr-card" id="primitive-qr-pay-badge">
      <div className="qr-svg-box" aria-label={`QR Code ${data.label}`}>
        <svg viewBox="0 0 21 21" width="100%" height="100%" shapeRendering="crispEdges">
          <rect width="21" height="21" fill="#F8FAFC" />
          {matrix.map((row, r) =>
            row.map((cell, c) =>
              cell ? <rect key={`${r}-${c}`} x={c} y={r} width="1" height="1" fill="#0A0F1D" /> : null
            )
          )}
        </svg>
      </div>

      <div style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column', gap: 5 }}>
        <div style={{ fontSize: 13, fontWeight: 600, color: 'var(--text-primary)' }}>{data.label}</div>
        {typeof data.amount_minor === 'number' && (
          <div className="tabular-nums" style={{ fontSize: 15.5, fontWeight: 700, color: 'var(--accent-finance)' }}>
            {formatMinorCurrency(data.amount_minor, data.currency ?? 'EUR')}
          </div>
        )}
        <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
          {data.nfc_ready && (
            <span className="badge badge--action">
              <Nfc size={11} />
              Sans contact NFC
            </span>
          )}
          <button type="button" className="micro-btn" onClick={handleCopy}>
            {copied ? <Check size={11} /> : <Copy size={11} />}
            {copied ? 'Copié ✓' : 'Copier le lien'}
          </button>
          {data.share_url && (
            <a href={data.share_url} className="micro-btn">
              <ExternalLink size={11} />
              Ouvrir
            </a>
          )}
        </div>
      </div>
    </div>
  );
};
