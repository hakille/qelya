import React, { useState } from 'react';
import { Check, Copy, ShieldCheck, X } from 'lucide-react';
import { formatMinorCurrency } from '../../lib/format';
import type { SingleUseVirtualCard } from '../../lib/types';

interface VirtualCardModalProps {
  card: SingleUseVirtualCard;
  onClose: () => void;
}

export const VirtualCardModal: React.FC<VirtualCardModalProps> = ({ card, onClose }) => {
  const [copied, setCopied] = useState(false);

  const copyPan = () => {
    void navigator.clipboard?.writeText(card.masked_pan).catch(() => {});
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  return (
    <div className="modal-sheet-backdrop" id="virtual-card-modal" role="dialog" aria-label="Carte virtuelle à usage unique">
      <div className="modal-sheet">
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <ShieldCheck size={17} color="#10B981" />
            <span style={{ fontSize: 14, fontWeight: 600 }}>Carte Virtuelle Éphémère</span>
          </div>
          <button type="button" id="btn-close-virtual-card" className="telemetry-close" onClick={onClose}>
            <X size={15} />
          </button>
        </div>

        <div className="virtual-card-plate">
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
            <span style={{ fontSize: 11, fontWeight: 600, letterSpacing: '0.06em', color: 'var(--text-secondary)' }}>
              QELYA VAULT • USAGE UNIQUE
            </span>
            <span className="badge badge--finance tabular-nums">
              Max {formatMinorCurrency(card.exact_amount_minor, card.currency)}
            </span>
          </div>

          <div className="virtual-card-pan tabular-nums">{card.masked_pan}</div>

          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', fontSize: 12 }}>
            <div>
              <div style={{ fontSize: 10, color: 'var(--text-muted)' }}>MARCHAND VERROUILLÉ</div>
              <div style={{ fontWeight: 600, marginTop: 2 }}>{card.merchant_name}</div>
            </div>
            <div style={{ display: 'flex', gap: 16 }}>
              <div>
                <div style={{ fontSize: 10, color: 'var(--text-muted)' }}>EXP</div>
                <div className="mono tabular-nums" style={{ fontWeight: 600, marginTop: 2 }}>
                  {card.expiry}
                </div>
              </div>
              <div>
                <div style={{ fontSize: 10, color: 'var(--text-muted)' }}>CVV</div>
                <div className="mono tabular-nums" style={{ fontWeight: 600, marginTop: 2 }}>
                  {card.cvv}
                </div>
              </div>
            </div>
          </div>
        </div>

        <div style={{ fontSize: 11.5, color: 'var(--text-secondary)', lineHeight: 1.45 }}>
          Cette carte s’autodétruit immédiatement après le premier débit autorisé de{' '}
          <strong className="tabular-nums" style={{ color: 'var(--text-primary)' }}>
            {formatMinorCurrency(card.exact_amount_minor, card.currency)}
          </strong>
          .
        </div>

        <button type="button" id="btn-copy-virtual-pan" className="vcard-cta-btn" onClick={copyPan}>
          {copied ? <Check size={15} /> : <Copy size={15} />}
          {copied ? 'Numéro copié dans le presse-papiers' : 'Copier le numéro de carte éphémère'}
        </button>
      </div>
    </div>
  );
};
