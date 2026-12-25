import React, { useEffect, useRef, useState } from 'react';
import { CheckCircle2, Clock, Compass, Wallet } from 'lucide-react';
import type {
  LivingTimelineData,
  MasterDeckState,
  RadarMerchant,
  RecentTransaction,
  SingleUseVirtualCard,
  SpendingAnalyticsResponse,
  VaultPayData,
} from '../../lib/types';
import { VaultPayCard } from './VaultPayCard';
import { LivingTimelineCard } from './LivingTimelineCard';
import { ExecutionDeckCard, type NewProjectPayload } from './ExecutionDeckCard';
import { SpatialRadarCard } from './SpatialRadarCard';

export interface TimelineAddEventPayload {
  title: string;
  time_label: string;
  location?: string;
}

export interface MasterDeckProps {
  deck: MasterDeckState;
  spendingAnalytics?: SpendingAnalyticsResponse | null;
  activeIndex: number;
  onChangeIndex: (index: number) => void;
  onControlSubscription: (
    subId: string,
    status: 'active' | 'frozen' | 'capped',
    limitMinor?: number
  ) => Promise<void>;
  onOpenQuickPay: () => void;
  onTimelineAction(
    eventId: string,
    action: 'notify_contact' | 'shift_15m' | 'add_event',
    payload?: TimelineAddEventPayload
  ): Promise<void>;
  onToggleProject: (projectId: string) => void | Promise<void>;
  onSelectRadarMerchant?: (merchant: RadarMerchant) => void;
  onAddProject?: (payload: NewProjectPayload) => void | Promise<void>;
  onTriggerIntent?: (command: string) => void;
  onQuickPayP2P?: (recipient: string, amountMinor: number, memo?: string) => void;
  onCreateVirtualCard?: (
    merchant: string,
    amountMinor: number,
    currency: string
  ) => Promise<SingleUseVirtualCard | null>;
  onSplitTransaction?: (tx: RecentTransaction) => void;
  onNotifyToast?: (message: string) => void;
  disableKeyboard?: boolean;
}

interface VaultPayForwardProps {
  data: VaultPayData;
  spendingAnalytics?: SpendingAnalyticsResponse | null;
  onControlSubscription: (
    subId: string,
    status: 'active' | 'frozen' | 'capped',
    limitMinor?: number
  ) => Promise<void>;
  onOpenQuickPay: () => void;
  onQuickPayP2P?: (recipient: string, amountMinor: number, memo?: string) => void;
  onCreateVirtualCard?: (
    merchant: string,
    amountMinor: number,
    currency: string
  ) => Promise<SingleUseVirtualCard | null>;
  onSplitTransaction?: (tx: RecentTransaction) => void;
  onTriggerIntent?: (command: string) => void;
  onNotifyToast?: (message: string) => void;
}

interface LivingTimelineForwardProps {
  data: LivingTimelineData;
  onTimelineAction(
    eventId: string,
    action: 'notify_contact' | 'shift_15m' | 'add_event',
    payload?: TimelineAddEventPayload
  ): Promise<void>;
  onTriggerIntent?: (command: string) => void;
}

const VaultPaySlot = VaultPayCard as unknown as React.ComponentType<VaultPayForwardProps>;
const LivingTimelineSlot = LivingTimelineCard as unknown as React.ComponentType<LivingTimelineForwardProps>;

const DECK_TABS = [
  { id: 'argent', label: 'Argent', Icon: Wallet, accent: '#10B981', border: 'rgba(16, 185, 129, 0.44)', bg: 'rgba(16, 185, 129, 0.14)' },
  { id: 'temps', label: 'Temps', Icon: Clock, accent: '#06B6D4', border: 'rgba(6, 182, 212, 0.44)', bg: 'rgba(6, 182, 212, 0.14)' },
  { id: 'projets', label: 'Projets', Icon: CheckCircle2, accent: '#8B5CF6', border: 'rgba(139, 92, 246, 0.46)', bg: 'rgba(139, 92, 246, 0.15)' },
  { id: 'autour', label: 'Autour', Icon: Compass, accent: '#F59E0B', border: 'rgba(245, 158, 11, 0.44)', bg: 'rgba(245, 158, 11, 0.14)' },
] as const;

export const MasterDeck: React.FC<MasterDeckProps> = ({
  deck,
  spendingAnalytics,
  activeIndex,
  onChangeIndex,
  onControlSubscription,
  onOpenQuickPay,
  onTimelineAction,
  onToggleProject,
  onSelectRadarMerchant,
  onAddProject,
  onTriggerIntent,
  onQuickPayP2P,
  onCreateVirtualCard,
  onSplitTransaction,
  onNotifyToast,
  disableKeyboard = false,
}) => {
  const [dragOffsetX, setDragOffsetX] = useState(0);
  const [isDragging, setIsDragging] = useState(false);
  const startXRef = useRef<number | null>(null);
  const startYRef = useRef<number | null>(null);
  const startTimeRef = useRef<number>(0);
  const lockedAxisRef = useRef<'x' | 'y' | null>(null);

  useEffect(() => {
    if (disableKeyboard) return;
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable)
      ) {
        return;
      }
      if (e.key === 'ArrowRight') {
        e.preventDefault();
        onChangeIndex(Math.min(DECK_TABS.length - 1, activeIndex + 1));
      } else if (e.key === 'ArrowLeft') {
        e.preventDefault();
        onChangeIndex(Math.max(0, activeIndex - 1));
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [activeIndex, disableKeyboard, onChangeIndex]);

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    const target = e.target as HTMLElement | null;
    if (
      target?.closest(
        'button, input, textarea, select, a, label, [role="slider"], .radar-pin-group'
      )
    ) {
      return;
    }
    startXRef.current = e.clientX;
    startYRef.current = e.clientY;
    startTimeRef.current = performance.now();
    lockedAxisRef.current = null;
    setIsDragging(true);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (startXRef.current === null || startYRef.current === null) return;
    const dx = e.clientX - startXRef.current;
    const dy = e.clientY - startYRef.current;

    if (!lockedAxisRef.current) {
      if (Math.abs(dx) > 10 && Math.abs(dx) > Math.abs(dy) * 1.15) {
        lockedAxisRef.current = 'x';
      } else if (Math.abs(dy) > 10) {
        lockedAxisRef.current = 'y';
      }
    }

    if (lockedAxisRef.current === 'x') {
      const atEdge = (activeIndex === 0 && dx > 0) || (activeIndex === DECK_TABS.length - 1 && dx < 0);
      setDragOffsetX(atEdge ? dx * 0.24 : dx);
    }
  };

  const finishDrag = () => {
    if (lockedAxisRef.current === 'x') {
      const elapsedMs = Math.max(16, performance.now() - startTimeRef.current);
      const velocity = dragOffsetX / elapsedMs; // px/ms
      const shouldAdvance = dragOffsetX < -58 || (dragOffsetX < -24 && velocity < -0.35);
      const shouldRetreat = dragOffsetX > 58 || (dragOffsetX > 24 && velocity > 0.35);

      if (shouldAdvance && activeIndex < DECK_TABS.length - 1) {
        onChangeIndex(activeIndex + 1);
      } else if (shouldRetreat && activeIndex > 0) {
        onChangeIndex(activeIndex - 1);
      }
    }
    startXRef.current = null;
    startYRef.current = null;
    lockedAxisRef.current = null;
    setIsDragging(false);
    setDragOffsetX(0);
  };

  return (
    <section className="master-deck-shell" aria-label="Espace principal">
      {/* Clean Consumer Pill Tab Navigation Bar */}
      <div
        className="master-deck-header"
        style={{
          padding: '4px 16px 10px',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <div
          role="tablist"
          aria-label="Sections principales"
          style={{
            width: '100%',
            display: 'grid',
            gridTemplateColumns: 'repeat(4, minmax(0, 1fr))',
            gap: 4,
            padding: 3,
            borderRadius: 999,
            background: '#0D1424',
            border: '1px solid #26324D',
          }}
        >
          {DECK_TABS.map(({ id, label, Icon, accent, border, bg }, idx) => {
            const active = idx === activeIndex;
            return (
              <button
                key={id}
                type="button"
                id={`deck-dot-${idx}`}
                role="tab"
                aria-selected={active}
                aria-label={label}
                onClick={() => onChangeIndex(idx)}
                style={{
                  height: 31,
                  borderRadius: 999,
                  display: 'inline-flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  gap: 5,
                  fontSize: 12,
                  fontWeight: 600,
                  letterSpacing: '-0.01em',
                  cursor: 'pointer',
                  background: active ? bg : 'transparent',
                  border: `1px solid ${active ? border : 'transparent'}`,
                  color: active ? '#F8FAFC' : '#94A3B8',
                  boxShadow: active ? `0 2px 12px ${bg}, inset 0 1px 0 rgba(248, 250, 252, 0.08)` : 'none',
                  transition: 'all 220ms cubic-bezier(0.22, 1, 0.36, 1)',
                }}
              >
                <Icon size={13} color={active ? accent : 'currentColor'} />
                <span>{label}</span>
              </button>
            );
          })}
        </div>
      </div>

      {/* Horizontal Spring-Inertia Swipe Track */}
      <div
        className="master-deck-viewport"
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={finishDrag}
        onPointerCancel={finishDrag}
      >
        <div
          className={`master-deck-track ${isDragging ? 'master-deck-track--dragging' : ''}`}
          style={{
            transform: `translate3d(calc(${-activeIndex * 100}% + ${dragOffsetX}px), 0, 0)`,
          }}
        >
          <div className="master-slide">
            <VaultPaySlot
              data={deck.vault_pay}
              spendingAnalytics={spendingAnalytics}
              onControlSubscription={onControlSubscription}
              onOpenQuickPay={onOpenQuickPay}
              onQuickPayP2P={onQuickPayP2P}
              onCreateVirtualCard={onCreateVirtualCard}
              onSplitTransaction={onSplitTransaction}
              onTriggerIntent={onTriggerIntent}
              onNotifyToast={onNotifyToast}
            />
          </div>

          <div className="master-slide">
            <LivingTimelineSlot
              data={deck.living_timeline}
              onTimelineAction={onTimelineAction}
              onTriggerIntent={onTriggerIntent}
            />
          </div>

          <div className="master-slide">
            <ExecutionDeckCard
              data={deck.execution_deck}
              onToggleProject={onToggleProject}
              onAddProject={onAddProject}
              onTriggerIntent={onTriggerIntent}
            />
          </div>

          <div className="master-slide">
            <SpatialRadarCard
              data={deck.spatial_radar}
              onTriggerIntent={onTriggerIntent}
              onSelectMerchant={onSelectRadarMerchant}
            />
          </div>
        </div>
      </div>
    </section>
  );
};
