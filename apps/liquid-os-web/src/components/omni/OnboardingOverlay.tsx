import React from 'react';
import { ArrowRight, ScanEye, Split, Utensils } from 'lucide-react';
import { QelyaMark } from '../common/QelyaMark';

interface OnboardingOverlayProps {
  onLaunchIntent: (cmd: string) => void;
  onLaunchVision: () => void;
  onDismiss: () => void;
}

export const OnboardingOverlay: React.FC<OnboardingOverlayProps> = ({
  onLaunchIntent,
  onLaunchVision,
  onDismiss,
}) => {
  return (
    <div className="os-overlay" id="onboarding-overlay" role="dialog" aria-label="Bienvenue sur Qelya">
      <div className="onboarding-wrap">
        <div className="onboarding-hero" style={{ gap: 14, marginTop: 18 }}>
          <div
            className="onboarding-mark"
            style={{
              width: 48,
              height: 48,
              borderRadius: 15,
              background: 'linear-gradient(145deg, rgba(59, 130, 246, 0.2) 0%, rgba(21, 29, 47, 0.96) 100%)',
              border: '1px solid rgba(59, 130, 246, 0.42)',
              boxShadow: '0 10px 28px rgba(59, 130, 246, 0.16)',
            }}
          >
            <QelyaMark size={28} />
          </div>

          <h1
            className="onboarding-title"
            style={{ fontSize: 28, fontWeight: 700, letterSpacing: '-0.035em', lineHeight: 1.1 }}
          >
            Qelya
          </h1>

          <p className="onboarding-desc" style={{ fontSize: 14.5, lineHeight: 1.55, color: '#94A3B8' }}>
            Fini les dizaines d&apos;applications. Demandez en 2 mots ou visez avec L&apos;Œil — agissez en un geste.
          </p>
        </div>

        <div className="onboarding-pills" style={{ gap: 11 }}>
          <button
            type="button"
            id="onboarding-launch-split"
            className="onboarding-launch-btn"
            onClick={() => {
              onDismiss();
              onLaunchIntent('split 48 3');
            }}
          >
            <div style={{ display: 'flex', alignItems: 'center', gap: 13 }}>
              <span
                style={{
                  width: 36,
                  height: 36,
                  borderRadius: 11,
                  background: 'rgba(16, 185, 129, 0.14)',
                  border: '1px solid rgba(16, 185, 129, 0.34)',
                  display: 'inline-flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  flexShrink: 0,
                }}
              >
                <Split size={17} color="#10B981" />
              </span>
              <div>
                <div className="onboarding-launch-title">Partager une addition 48 €</div>
                <div className="onboarding-launch-sub">Répartir à 3 au centime près et envoyer le lien</div>
              </div>
            </div>
            <ArrowRight size={16} color="#64748B" />
          </button>

          <button
            type="button"
            id="onboarding-launch-resto"
            className="onboarding-launch-btn"
            onClick={() => {
              onDismiss();
              onLaunchIntent('resto 15e 5min');
            }}
          >
            <div style={{ display: 'flex', alignItems: 'center', gap: 13 }}>
              <span
                style={{
                  width: 36,
                  height: 36,
                  borderRadius: 11,
                  background: 'rgba(59, 130, 246, 0.14)',
                  border: '1px solid rgba(59, 130, 246, 0.34)',
                  display: 'inline-flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  flexShrink: 0,
                }}
              >
                <Utensils size={17} color="#3B82F6" />
              </span>
              <div>
                <div className="onboarding-launch-title">Trouver un déjeuner &lt; 15 €</div>
                <div className="onboarding-launch-sub">Adresses à 5 min à pied et paiement sécurisé</div>
              </div>
            </div>
            <ArrowRight size={16} color="#64748B" />
          </button>

          <button
            type="button"
            id="onboarding-launch-vision"
            className="onboarding-launch-btn"
            onClick={() => {
              onDismiss();
              onLaunchVision();
            }}
          >
            <div style={{ display: 'flex', alignItems: 'center', gap: 13 }}>
              <span
                style={{
                  width: 36,
                  height: 36,
                  borderRadius: 11,
                  background: 'rgba(245, 158, 11, 0.14)',
                  border: '1px solid rgba(245, 158, 11, 0.34)',
                  display: 'inline-flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  flexShrink: 0,
                }}
              >
                <ScanEye size={17} color="#F59E0B" />
              </span>
              <div>
                <div className="onboarding-launch-title">Scanner avec L’Œil</div>
                <div className="onboarding-launch-sub">Addition, menu japonais, affiche ou produit en rayon</div>
              </div>
            </div>
            <ArrowRight size={16} color="#64748B" />
          </button>
        </div>

        <button
          type="button"
          id="btn-onboarding-dismiss"
          className="onboarding-skip-btn"
          onClick={onDismiss}
          style={{
            color: '#CBD5E1',
            borderColor: 'rgba(51, 67, 102, 0.72)',
          }}
        >
          Découvrir mon espace ›
        </button>
      </div>
    </div>
  );
};
