import React, { useEffect, useState } from 'react';
import { Check, Copy, ExternalLink, Lock, RotateCcw, Send, Share2, Unlock, UserPlus } from 'lucide-react';
import {
  formatMinorCurrency,
  rebalanceSplitExact,
  updateParticipantShareExact,
} from '../../lib/format';
import { tactileFeedback } from '../../lib/haptics';
import type { SplitAllocator, SplitParticipant } from '../../lib/types';

interface SplitAllocatorViewProps {
  data: SplitAllocator;
  onShareCard?: () => Promise<{ share_id: string; share_url: string } | null>;
}

const FRIEND_NAME_POOL = ['Sofia', 'Youssef', 'Lucas', 'Chloé', 'Théo', 'Inès', 'Hugo', 'Lina'];

function isSelfParticipant(name: string): boolean {
  const n = name.trim().toLowerCase();
  return n === 'moi' || n === 'vous' || n.startsWith('moi ') || n.startsWith('alex');
}

export const SplitAllocatorView: React.FC<SplitAllocatorViewProps> = ({ data, onShareCard }) => {
  const [participants, setParticipants] = useState<SplitParticipant[]>(data.participants);
  const [requestsSentIds, setRequestsSentIds] = useState<Record<string, boolean>>({});
  const [shareInfo, setShareInfo] = useState<{ share_id: string; share_url: string } | null>(null);
  const [sharing, setSharing] = useState(false);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    setParticipants(data.participants);
    setRequestsSentIds({});
  }, [data.participants, data.total_minor]);

  const currentSum = participants.reduce((acc, p) => acc + p.share_minor, 0);
  const exactMatch = currentSum === data.total_minor;
  const anyRequestSent = Object.keys(requestsSentIds).length > 0;

  const handleSliderChange = (participantId: string, newMinor: number) => {
    setParticipants((prev) =>
      updateParticipantShareExact(data.total_minor, prev, participantId, newMinor)
    );
  };

  const toggleLock = (participantId: string) => {
    setParticipants((prev) =>
      prev.map((p) => (p.id === participantId ? { ...p, locked: !p.locked } : p))
    );
  };

  const handleEqualize = () => {
    setParticipants((prev) =>
      rebalanceSplitExact(
        data.total_minor,
        prev.map((p) => (p.paid ? p : { ...p, locked: false }))
      )
    );
  };

  const handleAddFriend = () => {
    setParticipants((prev) => {
      const existingNames = new Set(prev.map((p) => p.name.trim().toLowerCase()));
      const nextName =
        FRIEND_NAME_POOL.find((n) => !existingNames.has(n.toLowerCase())) ??
        `Ami ${prev.length + 1}`;
      const newParticipant: SplitParticipant = {
        id: `friend-${Date.now().toString(36)}-${prev.length + 1}`,
        name: nextName,
        share_minor: 0,
        locked: false,
        paid: false,
      };
      return rebalanceSplitExact(
        data.total_minor,
        [...prev.map((p) => (p.paid ? p : { ...p, locked: false })), newParticipant]
      );
    });
  };

  const handleSendRequests = () => {
    const nextSent: Record<string, boolean> = {};
    const nonSelfUnpaid = participants.filter((p) => !p.paid && !isSelfParticipant(p.name));
    const targets = nonSelfUnpaid.length > 0 ? nonSelfUnpaid : participants.filter((p) => !p.paid);
    targets.forEach((p) => {
      nextSent[p.id] = true;
    });
    setRequestsSentIds(nextSent);
    tactileFeedback.playSettledChime();
  };

  const handleShare = async () => {
    if (!onShareCard) return;
    setSharing(true);
    try {
      const res = await onShareCard();
      if (res) setShareInfo(res);
    } finally {
      setSharing(false);
    }
  };

  const copyShareUrl = () => {
    if (!shareInfo) return;
    const fullUrl = `${window.location.origin}${shareInfo.share_url}`;
    void navigator.clipboard?.writeText(fullUrl).catch(() => {});
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  return (
    <div className="prim-split" id="primitive-split-allocator">
      <div className="prim-split-head">
        <div>
          <div style={{ fontSize: 12.5, fontWeight: 600, color: 'var(--text-primary)' }}>
            Répartition au centime près
          </div>
          <div style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
            {participants.length} personnes • Glissez pour ajuster
          </div>
        </div>
        <span className={`badge tabular-nums ${exactMatch ? 'badge--finance' : 'badge--alert'}`}>
          {exactMatch ? '✓ Total exact' : 'Écart'} {formatMinorCurrency(currentSum, data.currency)}
        </span>
      </div>

      <div style={{ display: 'flex', flexDirection: 'column', gap: 7 }}>
        {participants.map((p) => {
          const requestSent = Boolean(requestsSentIds[p.id]);
          const initial = p.name.trim().charAt(0).toUpperCase() || '?';
          return (
            <div key={p.id} className="prim-split-row" id={`split-row-${p.id}`}>
              <div className="prim-split-row-top">
                <div className="prim-split-name">
                  <span
                    aria-hidden="true"
                    style={{
                      width: 22,
                      height: 22,
                      borderRadius: '50%',
                      background: isSelfParticipant(p.name)
                        ? 'rgba(59, 130, 246, 0.2)'
                        : 'rgba(148, 163, 184, 0.14)',
                      border: `1px solid ${
                        isSelfParticipant(p.name)
                          ? 'rgba(59, 130, 246, 0.42)'
                          : 'rgba(148, 163, 184, 0.24)'
                      }`,
                      color: isSelfParticipant(p.name) ? '#3B82F6' : '#E2E8F0',
                      fontSize: 10.5,
                      fontWeight: 700,
                      display: 'inline-flex',
                      alignItems: 'center',
                      justifyContent: 'center',
                      flexShrink: 0,
                    }}
                  >
                    {initial}
                  </span>
                  <span>{p.name}</span>
                  {p.paid && <span className="badge badge--finance">Payé ✓</span>}
                  {!p.paid && requestSent && (
                    <span className="badge badge--finance" style={{ fontSize: 10 }}>
                      Demande envoyée ✓
                    </span>
                  )}
                  {!p.paid && (
                    <button
                      type="button"
                      aria-label={p.locked ? `Déverrouiller ${p.name}` : `Verrouiller ${p.name}`}
                      onClick={() => toggleLock(p.id)}
                      style={{
                        color: p.locked ? 'var(--accent-alert)' : 'var(--text-muted)',
                        display: 'inline-flex',
                        alignItems: 'center',
                      }}
                    >
                      {p.locked ? <Lock size={12} /> : <Unlock size={12} />}
                    </button>
                  )}
                </div>
                <span className="mono tabular-nums" style={{ fontSize: 13.5, fontWeight: 650 }}>
                  {formatMinorCurrency(p.share_minor, data.currency)}
                </span>
              </div>

              {!p.paid && (
                <input
                  type="range"
                  id={`split-slider-${p.id}`}
                  className="prim-split-slider liquid-slider"
                  min={0}
                  max={data.total_minor}
                  step={10}
                  value={p.share_minor}
                  aria-label={`Part de ${p.name}`}
                  onChange={(e) => handleSliderChange(p.id, Number(e.target.value))}
                />
              )}
            </div>
          );
        })}
      </div>

      {/* Quick Utility Controls: + Ami & Égaliser */}
      <div className="prim-split-footer" style={{ gap: 6 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
          <button
            type="button"
            id="btn-split-add-friend"
            className="micro-btn"
            onClick={handleAddFriend}
          >
            <UserPlus size={12} />
            + Ami
          </button>

          <button
            type="button"
            id="btn-split-equalize"
            className="micro-btn"
            onClick={handleEqualize}
          >
            <RotateCcw size={12} />
            Égaliser
          </button>
        </div>

        {onShareCard && (
          <button
            type="button"
            id="btn-split-share-viral"
            className="micro-btn"
            disabled={sharing}
            onClick={handleShare}
          >
            <Share2 size={12} />
            {sharing ? 'Création…' : 'Partager le lien'}
          </button>
        )}
      </div>

      {/* Primary Action: Envoyer les demandes */}
      <button
        type="button"
        id="btn-split-send-requests"
        onClick={handleSendRequests}
        style={{
          width: '100%',
          height: 38,
          borderRadius: 11,
          background: anyRequestSent ? 'rgba(16, 185, 129, 0.16)' : '#10B981',
          border: `1px solid ${anyRequestSent ? 'rgba(16, 185, 129, 0.45)' : '#10B981'}`,
          color: anyRequestSent ? '#10B981' : '#04120D',
          fontSize: 12.5,
          fontWeight: 650,
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          gap: 7,
          transition: 'all 160ms ease',
        }}
      >
        {anyRequestSent ? <Check size={14} strokeWidth={2.8} /> : <Send size={13} />}
        <span>{anyRequestSent ? 'Demandes envoyées ✓' : 'Envoyer les demandes'}</span>
      </button>

      {shareInfo && (
        <div className="share-link-box" id="split-share-result">
          <span className="mono" style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
            {shareInfo.share_url}
          </span>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexShrink: 0 }}>
            <button
              type="button"
              onClick={copyShareUrl}
              aria-label="Copier le lien"
              style={{ display: 'inline-flex', alignItems: 'center', color: 'inherit' }}
            >
              {copied ? <Check size={14} /> : <Copy size={14} />}
            </button>
            <a
              href={shareInfo.share_url}
              id="link-open-shared-card"
              aria-label="Ouvrir la carte partagée"
              style={{ display: 'inline-flex', alignItems: 'center', color: 'inherit' }}
            >
              <ExternalLink size={14} />
            </a>
          </div>
        </div>
      )}
    </div>
  );
};
