import React, { useEffect } from 'react';
import { createPortal } from 'react-dom';
import {
  CheckCircle2,
  Coffee,
  CreditCard,
  ShoppingBag,
  Split,
  Utensils,
  X,
} from 'lucide-react';
import { formatMinorCurrency } from '../../lib/format';
import { tactileFeedback } from '../../lib/haptics';
import type { RecentTransaction } from '../../lib/types';

export interface ReceiptSheetProps {
  transaction: RecentTransaction | null;
  onClose: () => void;
  onSplitTransaction?: (tx: RecentTransaction) => void;
  onTriggerIntent?: (command: string) => void;
}

function getMerchantAccent(category: string, name: string): {
  bg: string;
  color: string;
  border: string;
  icon: React.ReactNode;
} {
  const lower = `${category} ${name}`.toLowerCase();
  if (lower.includes('café') || lower.includes('cafe') || lower.includes('kitsuné')) {
    return {
      bg: 'rgba(245, 158, 11, 0.14)',
      color: '#FBBF24',
      border: 'rgba(245, 158, 11, 0.34)',
      icon: <Coffee size={19} />,
    };
  }
  if (lower.includes('bistro') || lower.includes('resto') || lower.includes('boulangerie') || lower.includes('miznon')) {
    return {
      bg: 'rgba(16, 185, 129, 0.14)',
      color: '#34D399',
      border: 'rgba(16, 185, 129, 0.34)',
      icon: <Utensils size={19} />,
    };
  }
  return {
    bg: 'rgba(59, 130, 246, 0.14)',
    color: '#60A5FA',
    border: 'rgba(59, 130, 246, 0.34)',
    icon: <ShoppingBag size={19} />,
  };
}

export const ReceiptSheet: React.FC<ReceiptSheetProps> = ({
  transaction,
  onClose,
  onSplitTransaction,
  onTriggerIntent,
}) => {
  useEffect(() => {
    if (!transaction) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [transaction, onClose]);

  if (!transaction) return null;

  const visual = getMerchantAccent(transaction.category, transaction.merchant_name);
  const receiptRef = `LQ-${transaction.id.replace(/[^a-zA-Z0-9]/g, '').toUpperCase().slice(0, 8)}`;

  const handleSplit = () => {
    tactileFeedback.playSuccessPop();
    if (onSplitTransaction) {
      onSplitTransaction(transaction);
    } else if (onTriggerIntent) {
      const amountStr = (transaction.amount_minor / 100).toFixed(2).replace(/\.00$/, '');
      onTriggerIntent(`split ${amountStr} 2`);
    }
    onClose();
  };

  const portalTarget =
    (typeof document !== 'undefined' &&
      (document.getElementById('liquid-os-chassis') ?? document.body)) ||
    null;

  const sheetNode = (
    <div
      className="sheet-backdrop"
      id="vault-receipt-sheet"
      role="dialog"
      aria-modal="true"
      aria-label={`Reçu ${transaction.merchant_name}`}
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="liquid-sheet">
        <div className="sheet-drag-handle" aria-hidden="true" />

        <div className="sheet-header">
          <div>
            <div className="sheet-title">Reçu numérique</div>
            <div className="sheet-subtitle">{transaction.timestamp}</div>
          </div>
          <button
            type="button"
            id="btn-receipt-x"
            className="sheet-close-btn"
            aria-label="Fermer le reçu"
            onClick={onClose}
          >
            <X size={15} />
          </button>
        </div>

        <div className="sheet-body">
          <div className="receipt-paper-card" style={{ gap: 15 }}>
            <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 8, textAlign: 'center' }}>
              <div
                style={{
                  width: 48,
                  height: 48,
                  borderRadius: 15,
                  background: visual.bg,
                  color: visual.color,
                  border: `1px solid ${visual.border}`,
                  display: 'inline-flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                }}
              >
                {visual.icon}
              </div>

              <div>
                <div style={{ fontSize: 16, fontWeight: 600, color: 'var(--text-primary)' }}>
                  {transaction.merchant_name}
                </div>
                <div style={{ fontSize: 12, color: 'var(--text-secondary)', marginTop: 2 }}>
                  {transaction.category}
                </div>
              </div>

              <div
                className="tabular-nums"
                style={{
                  fontSize: 32,
                  fontWeight: 700,
                  letterSpacing: '-0.03em',
                  color: 'var(--text-primary)',
                  lineHeight: 1.08,
                }}
              >
                −{formatMinorCurrency(transaction.amount_minor, transaction.currency)}
              </div>

              <span className="badge badge--finance">
                <CheckCircle2 size={12} />
                Confirmé
              </span>
            </div>

            <div
              aria-hidden="true"
              style={{ height: 1, borderTop: '1px dashed var(--border-strong)' }}
            />

            <div style={{ display: 'flex', flexDirection: 'column', gap: 10, fontSize: 12.5 }}>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12 }}>
                <span style={{ color: 'var(--text-muted)' }}>Date et heure</span>
                <span style={{ color: 'var(--text-primary)', fontWeight: 500 }}>{transaction.timestamp}</span>
              </div>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12 }}>
                <span style={{ color: 'var(--text-muted)' }}>Moyen de paiement</span>
                <span
                  style={{
                    color: 'var(--text-primary)',
                    fontWeight: 500,
                    display: 'inline-flex',
                    alignItems: 'center',
                    gap: 6,
                  }}
                >
                  <CreditCard size={13} color="#3B82F6" />
                  Carte Virtuelle Qelya
                </span>
              </div>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12 }}>
                <span style={{ color: 'var(--text-muted)' }}>Référence</span>
                <span className="mono" style={{ color: 'var(--text-secondary)', fontSize: 11.5 }}>
                  {receiptRef}
                </span>
              </div>
            </div>
          </div>
        </div>

        <div className="sheet-footer">
          <button
            type="button"
            id="btn-receipt-split"
            className="sheet-primary-btn"
            onClick={handleSplit}
          >
            <Split size={15} />
            Partager cette addition
          </button>

          <button
            type="button"
            id="btn-receipt-close"
            className="sheet-secondary-btn"
            onClick={onClose}
          >
            Fermer
          </button>
        </div>
      </div>
    </div>
  );

  return portalTarget ? createPortal(sheetNode, portalTarget) : sheetNode;
};
