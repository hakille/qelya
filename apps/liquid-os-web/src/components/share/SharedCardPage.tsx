import React, { useEffect, useState } from 'react';
import { ArrowLeft, Check, ShieldCheck } from 'lucide-react';
import { apiExecutePayment, apiGetSharedCard, apiShareCard } from '../../lib/api';
import type { CardSchema, PaymentReceipt } from '../../lib/types';
import { QelyaMark } from '../common/QelyaMark';
import { PrimitiveRenderer } from '../primitives/PrimitiveRenderer';

interface SharedCardPageProps {
  shareId: string;
}

export const SharedCardPage: React.FC<SharedCardPageProps> = ({ shareId }) => {
  const [card, setCard] = useState<CardSchema | null>(null);
  const [loading, setLoading] = useState(true);
  const [statusNotice, setStatusNotice] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    const load = async () => {
      setLoading(true);
      const res = await apiGetSharedCard(shareId);
      if (active) {
        setCard(res.data.card);
        setLoading(false);
      }
    };
    void load();
    return () => {
      active = false;
    };
  }, [shareId]);

  const showNotice = (msg: string) => {
    setStatusNotice(msg);
    window.setTimeout(() => {
      setStatusNotice((prev) => (prev === msg ? null : prev));
    }, 2800);
  };

  const handlePay = async (params: {
    challenge_id: string;
    idempotency_key: string;
    hold_duration_ms: number;
    merchant_name: string;
    amount_minor: number;
    currency: string;
  }): Promise<PaymentReceipt | null> => {
    const res = await apiExecutePayment(params);
    showNotice(`Paiement confirmé pour ${res.data.receipt.merchant_name}`);
    return res.data.receipt;
  };

  const handleShare = async () => {
    if (!card) return null;
    const res = await apiShareCard(card);
    const fullUrl = `${window.location.origin}${res.data.share_url}`;
    void navigator.clipboard?.writeText(fullUrl).catch(() => {});
    showNotice('Lien copié dans le presse-papiers');
    return res.data;
  };

  return (
    <main className="shared-page" id="shared-card-route">
      <div className="shared-card-container">
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10 }}>
          <a href="/" id="link-back-to-os" className="stage-pill">
            <ArrowLeft size={14} />
            <span>Qelya</span>
          </a>
          <span className="badge badge--finance">
            <ShieldCheck size={12} />
            <span>Carte vérifiée</span>
          </span>
        </div>

        {loading || !card ? (
          <div
            className="ephemeral-card"
            style={{ animation: 'none', padding: 24, textAlign: 'center', color: 'var(--text-secondary)', fontSize: 13 }}
          >
            Ouverture de la carte partagée…
          </div>
        ) : (
          <article className="ephemeral-card" style={{ animation: 'none' }} id="shared-card-content">
            <header className="ephemeral-header" style={{ padding: '16px 16px 4px' }}>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: 8 }}>
                <span className="badge badge--action">Carte partagée</span>
                <span className="badge badge--neutral">Sans compte requis</span>
              </div>
              <h1 className="ephemeral-title">{card.title}</h1>
              {card.subtitle && <p className="ephemeral-subtitle">{card.subtitle}</p>}
            </header>
            <div className="ephemeral-body" style={{ padding: '10px 16px 18px' }}>
              {card.nodes.map((node, idx) => (
                <PrimitiveRenderer
                  key={`${card.card_id}-${idx}`}
                  node={node}
                  handlers={{
                    onExecutePayment: handlePay,
                    onShareCard: handleShare,
                    onRunIntent: () => showNotice('Ouvrez Qelya pour continuer cette action'),
                  }}
                />
              ))}
            </div>
          </article>
        )}

        {statusNotice && (
          <div
            role="status"
            style={{
              padding: '9px 14px',
              borderRadius: 999,
              background: 'rgba(16, 185, 129, 0.14)',
              border: '1px solid rgba(16, 185, 129, 0.42)',
              color: '#A7F3D0',
              fontSize: 12,
              fontWeight: 500,
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
              gap: 6,
            }}
          >
            <Check size={13} color="#10B981" />
            <span>{statusNotice}</span>
          </div>
        )}

        <section className="shared-install-banner" aria-label="Obtenir Qelya">
          <div style={{ display: 'flex', alignItems: 'center', gap: 11 }}>
            <div className="stage-brand-mark">
              <QelyaMark size={18} />
            </div>
            <div>
              <div style={{ fontSize: 13.5, fontWeight: 650, color: 'var(--text-primary)' }}>
                Qelya
              </div>
              <div style={{ fontSize: 11.5, color: 'var(--text-secondary)' }}>
                Agissez, partagez et payez en un geste — sans installer d&apos;app.
              </div>
            </div>
          </div>
          <a
            href="/"
            id="btn-get-liquid-cards"
            style={{
              height: 34,
              padding: '0 14px',
              borderRadius: 999,
              background: '#3B82F6',
              color: '#F8FAFC',
              fontSize: 12,
              fontWeight: 600,
              display: 'inline-flex',
              alignItems: 'center',
              justifyContent: 'center',
              flexShrink: 0,
            }}
          >
            Obtenir Qelya
          </a>
        </section>
      </div>
    </main>
  );
};
