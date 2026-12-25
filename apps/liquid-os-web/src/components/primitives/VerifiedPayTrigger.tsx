import React, { useCallback, useEffect, useRef, useState } from 'react';
import { Check, Fingerprint, ShieldCheck } from 'lucide-react';
import { formatMinorCurrency } from '../../lib/format';
import { tactileFeedback } from '../../lib/haptics';
import type { PaymentReceipt, VerifiedPayTrigger as VerifiedPayTriggerData } from '../../lib/types';

interface VerifiedPayTriggerProps {
  data: VerifiedPayTriggerData;
  onExecutePayment: (params: {
    challenge_id: string;
    idempotency_key: string;
    hold_duration_ms: number;
    merchant_name: string;
    amount_minor: number;
    currency: string;
  }) => Promise<PaymentReceipt | null>;
}

function formatConsumerRail(rail: string): string {
  const normalized = rail.trim().toLowerCase();
  if (normalized === 'apple_pay' || normalized === 'apple pay') return 'Apple Pay';
  if (normalized === 'google_pay' || normalized === 'google pay') return 'Google Pay';
  if (
    normalized === 'sepa_instant' ||
    normalized === 'p2p' ||
    normalized.includes('transfert') ||
    normalized.includes('virement')
  ) {
    return 'Transfert instantané';
  }
  return 'Paiement sécurisé';
}

export const VerifiedPayTriggerView: React.FC<VerifiedPayTriggerProps> = ({ data, onExecutePayment }) => {
  const requiredHoldMs = Math.max(800, data.hold_duration_ms || 800);
  const [progress, setProgress] = useState(0);
  const [holding, setHolding] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [receipt, setReceipt] = useState<PaymentReceipt | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const rafRef = useRef<number | null>(null);
  const startTimeRef = useRef<number | null>(null);
  const completedRef = useRef(false);
  const idempotencyKeyRef = useRef(`idem-${data.challenge_id}-${Date.now().toString(36)}`);

  // Reset if a different challenge replaces this node in place
  useEffect(() => {
    idempotencyKeyRef.current = `idem-${data.challenge_id}-${Date.now().toString(36)}`;
    completedRef.current = false;
    setProgress(0);
    setHolding(false);
    setSubmitting(false);
    setReceipt(null);
    setErrorMsg(null);
  }, [data.challenge_id]);

  const cancelHold = useCallback(() => {
    if (rafRef.current !== null) {
      cancelAnimationFrame(rafRef.current);
      rafRef.current = null;
    }
    startTimeRef.current = null;
    setHolding(false);
    tactileFeedback.stopHoldRamp();
    if (!completedRef.current) {
      setProgress(0);
    }
  }, []);

  useEffect(() => {
    return () => {
      if (rafRef.current !== null) cancelAnimationFrame(rafRef.current);
      tactileFeedback.stopHoldRamp();
    };
  }, []);

  const triggerSettlement = useCallback(
    async (actualDurationMs: number) => {
      completedRef.current = true;
      setSubmitting(true);
      setHolding(false);
      setErrorMsg(null);
      try {
        const res = await onExecutePayment({
          challenge_id: data.challenge_id,
          idempotency_key: idempotencyKeyRef.current,
          hold_duration_ms: Math.max(requiredHoldMs, Math.round(actualDurationMs)),
          merchant_name: data.merchant_name,
          amount_minor: data.amount_minor,
          currency: data.currency,
        });
        if (res) {
          tactileFeedback.playSettledChime();
          setReceipt(res);
        } else {
          completedRef.current = false;
          setProgress(0);
          setErrorMsg('Paiement non confirmé. Maintenez à nouveau.');
        }
      } catch {
        completedRef.current = false;
        setProgress(0);
        setErrorMsg('Impossible de finaliser. Réessayez.');
      } finally {
        setSubmitting(false);
      }
    },
    [data, onExecutePayment, requiredHoldMs]
  );

  const startHold = useCallback(() => {
    if (submitting || receipt || completedRef.current) return;
    setErrorMsg(null);
    setHolding(true);
    startTimeRef.current = performance.now();
    tactileFeedback.startHoldRamp();

    const tick = (now: number) => {
      if (startTimeRef.current === null) return;
      const elapsed = now - startTimeRef.current;
      const pct = Math.min(1, elapsed / requiredHoldMs);
      setProgress(pct);
      tactileFeedback.updateHoldProgress(pct);

      if (elapsed >= requiredHoldMs) {
        rafRef.current = null;
        startTimeRef.current = null;
        void triggerSettlement(elapsed);
        return;
      }
      rafRef.current = requestAnimationFrame(tick);
    };

    rafRef.current = requestAnimationFrame(tick);
  }, [receipt, requiredHoldMs, submitting, triggerSettlement]);

  const handleKeyDown = (e: React.KeyboardEvent<HTMLButtonElement>) => {
    if ((e.key === ' ' || e.key === 'Enter') && !e.repeat) {
      e.preventDefault();
      startHold();
    }
  };

  const handleKeyUp = (e: React.KeyboardEvent<HTMLButtonElement>) => {
    if (e.key === ' ' || e.key === 'Enter') {
      e.preventDefault();
      if (!completedRef.current) cancelHold();
    }
  };

  const formattedAmount = formatMinorCurrency(data.amount_minor, data.currency);
  const railLabel = formatConsumerRail(data.rail);

  if (receipt) {
    const settledAmount = formatMinorCurrency(receipt.amount_minor, receipt.currency);
    return (
      <div
        className="verified-pay-settled pay-success-burst"
        id={`pay-settled-${data.challenge_id}`}
        role="status"
        style={{
          padding: '12px 14px',
          borderRadius: 15,
          background: 'linear-gradient(135deg, rgba(16, 185, 129, 0.16) 0%, rgba(16, 185, 129, 0.08) 100%)',
          border: '1px solid rgba(16, 185, 129, 0.48)',
          display: 'flex',
          alignItems: 'center',
          gap: 12,
        }}
      >
        <div
          style={{
            width: 36,
            height: 36,
            borderRadius: '50%',
            background: '#10B981',
            color: '#061310',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            flexShrink: 0,
            boxShadow: '0 0 0 6px rgba(16, 185, 129, 0.18)',
          }}
        >
          <Check size={20} strokeWidth={3} />
        </div>
        <div style={{ flex: 1, minWidth: 0 }}>
          <div
            className="tabular-nums"
            style={{ fontSize: 14.5, fontWeight: 700, color: '#F8FAFC', letterSpacing: '-0.01em' }}
          >
            Payé • {settledAmount}
          </div>
          <div style={{ fontSize: 11.5, color: '#A7F3D0', marginTop: 1 }}>
            {receipt.merchant_name} • Reçu ajouté dans Argent
          </div>
        </div>
      </div>
    );
  }

  const pctRounded = Math.round(progress * 100);

  return (
    <div
      className="verified-pay-box verified-pay-v2"
      id={`verified-pay-${data.challenge_id}`}
      style={{
        padding: '10px 12px 11px',
        gap: 8,
        borderRadius: 16,
        background: 'linear-gradient(180deg, rgba(16, 25, 44, 0.96) 0%, rgba(11, 18, 34, 0.98) 100%)',
        border: '1px solid rgba(16, 185, 129, 0.34)',
      }}
    >
      {/* Compact High-Trust Header */}
      <div className="verified-pay-header" style={{ alignItems: 'center' }}>
        <span className="verified-pay-attestation" style={{ fontSize: 11, gap: 5 }}>
          <ShieldCheck size={13} />
          <span>Vérifié • Paiement sécurisé</span>
        </span>
        <span
          className="badge badge--neutral"
          style={{ fontSize: 10.5, padding: '2px 8px', height: 20 }}
        >
          {railLabel}
        </span>
      </div>

      {/* Merchant & Verified Amount */}
      <div className="verified-pay-summary" style={{ alignItems: 'center' }}>
        <div
          className="verified-pay-merchant"
          style={{
            fontSize: 13.5,
            fontWeight: 600,
            color: '#F8FAFC',
            overflow: 'hidden',
            textOverflow: 'ellipsis',
            whiteSpace: 'nowrap',
          }}
        >
          {data.merchant_name}
        </div>
        <div
          className="verified-pay-amount tabular-nums"
          style={{ fontSize: 18, fontWeight: 700, letterSpacing: '-0.02em', flexShrink: 0 }}
        >
          {formattedAmount}
        </div>
      </div>

      {/* Apple Pay-Grade 800ms Biometric Hold Track */}
      <button
        type="button"
        id="btn-verified-pay-hold"
        className={`verified-pay-hold-btn pay-hold-btn ${
          holding ? 'verified-pay-hold-btn--holding is-holding' : ''
        }`}
        disabled={submitting}
        aria-label={`Maintenir pour payer ${formattedAmount} à ${data.merchant_name}`}
        style={{
          height: 44,
          borderRadius: 12,
          background: '#151D2F',
          borderColor: holding ? '#10B981' : 'rgba(59, 130, 246, 0.42)',
        }}
        onPointerDown={(e) => {
          e.preventDefault();
          e.currentTarget.setPointerCapture(e.pointerId);
          startHold();
        }}
        onPointerUp={(e) => {
          if (e.currentTarget.hasPointerCapture(e.pointerId)) {
            e.currentTarget.releasePointerCapture(e.pointerId);
          }
          if (!completedRef.current) cancelHold();
        }}
        onPointerCancel={() => {
          if (!completedRef.current) cancelHold();
        }}
        onKeyDown={handleKeyDown}
        onKeyUp={handleKeyUp}
      >
        <span
          className="verified-pay-fill pay-hold-fill"
          style={{
            width: `${pctRounded}%`,
            background:
              'linear-gradient(90deg, rgba(59, 130, 246, 0.72) 0%, rgba(16, 185, 129, 0.88) 100%)',
            transition: holding ? 'none' : 'width 280ms cubic-bezier(0.22, 1, 0.36, 1)',
          }}
        />
        <span className="verified-pay-hold-content" style={{ fontSize: 13, fontWeight: 600 }}>
          <Fingerprint
            size={17}
            color={holding ? '#F8FAFC' : '#3B82F6'}
            style={{
              transform: holding ? 'scale(1.08)' : 'scale(1)',
              transition: 'transform 160ms ease, color 160ms ease',
            }}
          />
          {submitting ? (
            <span>Confirmation…</span>
          ) : holding ? (
            <span className="tabular-nums">Validation… {pctRounded}%</span>
          ) : (
            <span>Maintenir pour payer</span>
          )}
        </span>
      </button>

      {errorMsg && (
        <div style={{ fontSize: 11, color: '#F59E0B' }} role="alert">
          {errorMsg}
        </div>
      )}
    </div>
  );
};
