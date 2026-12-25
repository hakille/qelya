import React, { useEffect, useMemo, useState } from 'react';
import { createPortal } from 'react-dom';
import {
  ArrowUpRight,
  Check,
  Copy,
  Delete,
  Nfc,
  QrCode,
  Send,
  ShieldCheck,
  X,
} from 'lucide-react';
import { formatMinorCurrency, generateQrMatrix } from '../../lib/format';
import { tactileFeedback } from '../../lib/haptics';

export type QuickPayMode = 'send' | 'receive';

export interface QuickPaySheetProps {
  open?: boolean;
  initialMode?: QuickPayMode;
  remainingMinor: number;
  currency: string;
  onClose: () => void;
  onQuickPayP2P?: (recipient: string, amountMinor: number, memo?: string) => void;
  onTriggerIntent?: (command: string) => void;
}

interface FrequentContact {
  id: string;
  name: string;
  initials: string;
}

const FREQUENT_CONTACTS: FrequentContact[] = [
  { id: 'camille', name: 'Camille', initials: 'CM' },
  { id: 'leo', name: 'Léo', initials: 'LM' },
  { id: 'sofia', name: 'Sofia', initials: 'SB' },
  { id: 'youssef', name: 'Youssef', initials: 'YK' },
];

const KEYPAD_KEYS = ['1', '2', '3', '4', '5', '6', '7', '8', '9', ',', '0', '⌫'] as const;

const PERSONAL_PAY_LINK = 'qelya.pay/u/alex';
const PERSONAL_PAY_URL = 'https://qelya.pay/u/alex';

function parseRawAmountToMinor(raw: string): number {
  if (!raw) return 0;
  const normalized = raw.replace(',', '.');
  const num = Number.parseFloat(normalized);
  if (!Number.isFinite(num) || num <= 0) return 0;
  return Math.round(num * 100);
}

function formatDisplayAmount(raw: string, touched: boolean): string {
  if (!raw) return '0,00';
  if (!touched && !raw.includes(',')) {
    const val = Number.parseInt(raw, 10);
    if (Number.isFinite(val)) {
      return `${new Intl.NumberFormat('fr-FR').format(val)},00`;
    }
  }
  const [intPart, decPart] = raw.split(',');
  const parsedInt = intPart ? Number.parseInt(intPart, 10) : 0;
  const formattedInt = Number.isFinite(parsedInt)
    ? new Intl.NumberFormat('fr-FR').format(parsedInt)
    : '0';
  if (raw.includes(',')) {
    return `${formattedInt},${decPart ?? ''}`;
  }
  return `${formattedInt},00`;
}

export const QuickPaySheet: React.FC<QuickPaySheetProps> = ({
  open = true,
  initialMode = 'send',
  remainingMinor,
  currency,
  onClose,
  onQuickPayP2P,
  onTriggerIntent,
}) => {
  const [mode, setMode] = useState<QuickPayMode>(initialMode);
  const [selectedContactId, setSelectedContactId] = useState<string>(FREQUENT_CONTACTS[0].id);
  const [rawAmount, setRawAmount] = useState<string>('25');
  const [touched, setTouched] = useState<boolean>(false);
  const [memo, setMemo] = useState<string>('');
  const [copiedLink, setCopiedLink] = useState<boolean>(false);

  useEffect(() => {
    setMode(initialMode);
  }, [initialMode, open]);

  useEffect(() => {
    if (!open) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [open, onClose]);

  const qrMatrix = useMemo(() => generateQrMatrix(PERSONAL_PAY_URL), []);
  const selectedContact = useMemo(
    () => FREQUENT_CONTACTS.find((c) => c.id === selectedContactId) ?? FREQUENT_CONTACTS[0],
    [selectedContactId]
  );

  const amountMinor = useMemo(() => parseRawAmountToMinor(rawAmount), [rawAmount]);
  const displayAmount = useMemo(() => formatDisplayAmount(rawAmount, touched), [rawAmount, touched]);
  const exceedsBalance = amountMinor > remainingMinor;

  if (!open) return null;

  const handleModeSwitch = (nextMode: QuickPayMode) => {
    tactileFeedback.playTap('light');
    setMode(nextMode);
  };

  const handleKeyPress = (key: (typeof KEYPAD_KEYS)[number]) => {
    tactileFeedback.playTap('light');

    if (key === '⌫') {
      setTouched(true);
      setRawAmount((prev) => {
        if (!prev || prev.length <= 1) return '';
        return prev.slice(0, -1);
      });
      return;
    }

    if (key === ',') {
      setTouched(true);
      setRawAmount((prev) => {
        if (prev.includes(',')) return prev;
        if (!prev) return '0,';
        return `${prev},`;
      });
      return;
    }

    setRawAmount((prev) => {
      if (!touched) {
        setTouched(true);
        return key === '0' ? '0' : key;
      }
      if (prev.includes(',')) {
        const [, dec] = prev.split(',');
        if ((dec ?? '').length >= 2) return prev;
        return `${prev}${key}`;
      }
      if (prev === '0') return key;
      if (prev.length >= 5) return prev;
      return `${prev}${key}`;
    });
  };

  const handleSubmitSend = () => {
    if (amountMinor <= 0) return;
    tactileFeedback.playSuccessPop();
    const cleanMemo = memo.trim() || undefined;
    if (onQuickPayP2P) {
      onQuickPayP2P(selectedContact.name, amountMinor, cleanMemo);
    } else if (onTriggerIntent) {
      const amountQuery = (amountMinor / 100).toFixed(2).replace(/\.00$/, '');
      onTriggerIntent(`envoyer ${amountQuery} ${selectedContact.name.toLowerCase()}`);
    }
    onClose();
  };

  const handleCopyPayLink = () => {
    tactileFeedback.playSuccessPop();
    void navigator.clipboard?.writeText(PERSONAL_PAY_URL).catch(() => {});
    setCopiedLink(true);
    window.setTimeout(() => setCopiedLink(false), 2000);
  };

  const portalTarget =
    (typeof document !== 'undefined' &&
      (document.getElementById('liquid-os-chassis') ?? document.body)) ||
    null;

  const sheetNode = (
    <div
      className="sheet-backdrop"
      id="master-quick-pay-sheet"
      role="dialog"
      aria-modal="true"
      aria-label="Envoyer ou recevoir de l'argent"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="liquid-sheet">
        <div className="sheet-drag-handle" aria-hidden="true" />

        <div className="sheet-header">
          <div>
            <div className="sheet-title">Transfert rapide</div>
            <div className="sheet-subtitle tabular-nums">
              Reste-à-vivre : {formatMinorCurrency(remainingMinor, currency)}
            </div>
          </div>
          <button
            type="button"
            id="btn-close-quick-pay"
            className="sheet-close-btn"
            aria-label="Fermer"
            onClick={onClose}
          >
            <X size={15} />
          </button>
        </div>

        <div className="sheet-body" style={{ gap: 13 }}>
          {/* Segmented Envoyer / Recevoir Switch */}
          <div className="quickpay-tabs" role="tablist" aria-label="Mode de transfert">
            <button
              type="button"
              role="tab"
              id="btn-quickpay-tab-send"
              aria-selected={mode === 'send'}
              className={`quickpay-tab ${mode === 'send' ? 'is-active' : ''}`}
              onClick={() => handleModeSwitch('send')}
              style={{ display: 'inline-flex', alignItems: 'center', justifyContent: 'center', gap: 6 }}
            >
              <Send size={12} />
              Envoyer
            </button>
            <button
              type="button"
              role="tab"
              id="btn-quickpay-tab-receive"
              aria-selected={mode === 'receive'}
              className={`quickpay-tab ${mode === 'receive' ? 'is-active' : ''}`}
              onClick={() => handleModeSwitch('receive')}
              style={{ display: 'inline-flex', alignItems: 'center', justifyContent: 'center', gap: 6 }}
            >
              <QrCode size={12} />
              Recevoir (QR / NFC)
            </button>
          </div>

          {mode === 'send' ? (
            <>
              {/* Frequent Contacts */}
              <div
                className="quickpay-contacts"
                role="radiogroup"
                aria-label="Contacts fréquents"
              >
                {FREQUENT_CONTACTS.map((contact) => {
                  const isSelected = contact.id === selectedContact.id;
                  return (
                    <button
                      key={contact.id}
                      type="button"
                      id={`btn-quickpay-contact-${contact.id}`}
                      role="radio"
                      aria-checked={isSelected}
                      className={`contact-avatar-btn ${isSelected ? 'is-selected' : ''}`}
                      onClick={() => {
                        tactileFeedback.playTap('light');
                        setSelectedContactId(contact.id);
                      }}
                    >
                      <span className="contact-avatar-circle">{contact.initials}</span>
                      <span className="contact-avatar-name">{contact.name}</span>
                    </button>
                  );
                })}
              </div>

              {/* Large Live Tabular Amount */}
              <div className="quickpay-amount-display">
                <div
                  id="quickpay-amount-display"
                  className="quickpay-amount-value tabular-nums"
                  style={{ color: exceedsBalance ? 'var(--accent-alert)' : undefined }}
                >
                  {displayAmount} €
                </div>
                <div
                  className="quickpay-amount-hint tabular-nums"
                  style={{ color: exceedsBalance ? 'var(--accent-alert)' : undefined }}
                >
                  {exceedsBalance
                    ? `Dépasse votre reste-à-vivre (${formatMinorCurrency(remainingMinor, currency)})`
                    : `Pour ${selectedContact.name} • Transfert instantané sans frais`}
                </div>
              </div>

              {/* Optional Note Input */}
              <input
                type="text"
                id="quickpay-memo-input"
                className="sheet-input"
                value={memo}
                onChange={(e) => setMemo(e.target.value)}
                placeholder={`Ajouter une note pour ${selectedContact.name} (optionnel)…`}
                maxLength={48}
                style={{ height: 38, fontSize: 12.5 }}
              />

              {/* Custom Circular Tactile Keypad */}
              <div className="keypad-grid" aria-label="Clavier numérique">
                {KEYPAD_KEYS.map((key) => {
                  const isBackspace = key === '⌫';
                  const isMuted = isBackspace || key === ',';
                  return (
                    <button
                      key={key}
                      type="button"
                      id={isBackspace ? 'keypad-key-back' : `keypad-key-${key === ',' ? 'comma' : key}`}
                      className={`keypad-key ${isMuted ? 'keypad-key--muted' : ''}`}
                      aria-label={isBackspace ? 'Effacer' : key === ',' ? 'Virgule' : key}
                      onClick={() => handleKeyPress(key)}
                    >
                      {isBackspace ? <Delete size={18} /> : key}
                    </button>
                  );
                })}
              </div>
            </>
          ) : (
            /* Receive Mode */
            <div className="quickpay-qr-panel">
              <div>
                <div style={{ fontSize: 14.5, fontWeight: 600, color: 'var(--text-primary)' }}>
                  Alex Moreau
                </div>
                <div style={{ fontSize: 12, color: 'var(--text-secondary)', marginTop: 2 }}>
                  Faites scanner ce code ou approchez un téléphone
                </div>
              </div>

              <div className="quickpay-qr-frame">
                <svg
                  width="172"
                  height="172"
                  viewBox={`0 0 ${qrMatrix.length} ${qrMatrix.length}`}
                  role="img"
                  aria-label={`QR code personnel ${PERSONAL_PAY_LINK}`}
                  style={{ display: 'block', shapeRendering: 'crispEdges' }}
                >
                  <rect width={qrMatrix.length} height={qrMatrix.length} fill="#F8FAFC" />
                  {qrMatrix.map((row, r) =>
                    row.map((filled, c) =>
                      filled ? (
                        <rect
                          key={`${r}-${c}`}
                          x={c}
                          y={r}
                          width={1}
                          height={1}
                          rx={0.18}
                          fill="#0A0F1D"
                        />
                      ) : null
                    )
                  )}
                </svg>
              </div>

              <button
                type="button"
                id="btn-copy-personal-pay-link"
                className="sheet-secondary-btn"
                onClick={handleCopyPayLink}
                style={{
                  justifyContent: 'space-between',
                  padding: '0 14px',
                  height: 44,
                  borderColor: copiedLink ? 'var(--accent-finance-border)' : undefined,
                  background: copiedLink ? 'var(--accent-finance-soft)' : undefined,
                }}
              >
                <span className="mono" style={{ fontSize: 13, fontWeight: 600 }}>
                  {PERSONAL_PAY_LINK}
                </span>
                <span
                  style={{
                    display: 'inline-flex',
                    alignItems: 'center',
                    gap: 5,
                    fontSize: 12,
                    fontWeight: 600,
                    color: copiedLink ? 'var(--accent-finance)' : 'var(--accent-action)',
                  }}
                >
                  {copiedLink ? <Check size={14} /> : <Copy size={14} />}
                  {copiedLink ? 'Lien copié' : 'Copier'}
                </span>
              </button>

              <div className="nfc-pulse-badge" role="status">
                <span className="nfc-pulse-dot" aria-hidden="true" />
                <Nfc size={14} />
                <span>NFC sans contact prêt</span>
              </div>
            </div>
          )}
        </div>

        {mode === 'send' && (
          <div className="sheet-footer">
            <button
              type="button"
              id="btn-quickpay-prepare-send"
              className="sheet-primary-btn"
              disabled={amountMinor <= 0}
              onClick={handleSubmitSend}
            >
              <ShieldCheck size={16} />
              <span>Préparer l’envoi sécurisé</span>
              <ArrowUpRight size={15} />
            </button>
          </div>
        )}
      </div>
    </div>
  );

  return portalTarget ? createPortal(sheetNode, portalTarget) : sheetNode;
};
