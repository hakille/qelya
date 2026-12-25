import React from 'react';
import { Nfc, X } from 'lucide-react';
import { formatMinorCurrency } from '../../lib/format';
import { QrPayBadgeView } from '../primitives/QrPayBadgeView';

interface QuickPaySheetProps {
  remainingMinor: number;
  currency: string;
  onTriggerInstantPay: (cmd: string) => void;
  onClose: () => void;
}

export const QuickPaySheet: React.FC<QuickPaySheetProps> = ({
  remainingMinor,
  currency,
  onTriggerInstantPay,
  onClose,
}) => {
  return (
    <div className="modal-sheet-backdrop" id="quick-pay-modal" role="dialog" aria-label="Paiement rapide NFC et QR">
      <div className="modal-sheet">
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <Nfc size={17} color="#3B82F6" />
            <span style={{ fontSize: 14, fontWeight: 600 }}>Paiement Rapide NFC / QR</span>
          </div>
          <button type="button" id="btn-close-quick-pay" className="telemetry-close" onClick={onClose}>
            <X size={15} />
          </button>
        </div>

        <div style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
          Reste-à-vivre disponible :{' '}
          <strong className="tabular-nums" style={{ color: 'var(--accent-finance)' }}>
            {formatMinorCurrency(remainingMinor, currency)}
          </strong>
        </div>

        <QrPayBadgeView
          data={{
            label: 'Mon QR Qelya Pay (SEPA Instant / NFC)',
            payload: 'qelya://pay/u-primary?rail=sepa_instant&currency=EUR',
            nfc_ready: true,
            amount_minor: null,
            currency,
            share_url: null,
          }}
        />

        <div style={{ display: 'flex', flexDirection: 'column', gap: 7 }}>
          <div style={{ fontSize: 11, fontWeight: 600, color: 'var(--text-secondary)' }}>
            Déclencher un paiement attesté (800 ms) :
          </div>
          <div style={{ display: 'flex', gap: 7, flexWrap: 'wrap' }}>
            <button
              type="button"
              id="btn-quickpay-bakery"
              className="micro-btn micro-btn--finance"
              onClick={() => {
                onClose();
                onTriggerInstantPay('payer 12.50 boulangerie');
              }}
            >
              Boulangerie Poilâne • 12,50 €
            </button>
            <button
              type="button"
              id="btn-quickpay-split"
              className="micro-btn"
              onClick={() => {
                onClose();
                onTriggerInstantPay('split 48 3');
              }}
            >
              Split 48 € à 3
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
