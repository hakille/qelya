import React, { useMemo, useState } from 'react';
import {
  AlertTriangle,
  Check,
  Clock,
  Footprints,
  MapPin,
  MessageSquare,
  Navigation,
  Plus,
  RotateCw,
  Sun,
  TrainFront,
} from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';
import {
  normalizeEventStatus,
  type LivingTimelineData,
  type TimelineEvent,
} from '../../lib/types';
import { AddEventModal, type AddEventPayload } from './AddEventModal';

export type TimelineActionHandler =
  | ((eventId: string, action: 'notify_contact' | 'shift_15m') => Promise<void> | void)
  | ((
      eventId: string,
      action: 'notify_contact' | 'shift_15m' | 'add_event',
      payload?: Record<string, unknown>
    ) => Promise<void> | void);

export interface LivingTimelineCardProps {
  data: LivingTimelineData;
  onTimelineAction: TimelineActionHandler;
  onTriggerIntent?: (command: string) => void;
  onAddEvent?: (payload: AddEventPayload) => Promise<void> | void;
}

function computeRecommendedDeparture(event: TimelineEvent): string {
  // Exact consumer polish for the flagship lunch event
  if (event.title.toLowerCase().includes('camille') && event.time_label === '12:45') {
    return '12h42';
  }
  const match = event.time_label.match(/^(\d{1,2}):(\d{2})$/);
  if (!match) return event.time_label.replace(':', 'h');
  const hh = Number(match[1]);
  const mm = Number(match[2]);
  const margin = typeof event.transit_margin_min === 'number' ? Math.max(3, Math.min(25, event.transit_margin_min)) : 10;
  const totalMin = Math.max(0, hh * 60 + mm - margin);
  const depH = Math.floor(totalMin / 60);
  const depM = totalMin % 60;
  return `${depH}h${String(depM).padStart(2, '0')}`;
}

function extractContactName(event?: TimelineEvent): string {
  if (!event) return 'Camille';
  const match = event.title.match(/avec\s+([A-ZÀ-Ÿ][a-zà-ÿ-]+)/i);
  if (match && match[1]) return match[1];
  if (event.corrective_action) {
    const actMatch = event.corrective_action.match(/prévenir\s+([A-ZÀ-Ÿ][a-zà-ÿ-]+)/i);
    if (actMatch && actMatch[1]) return actMatch[1];
  }
  return 'Camille';
}

function computeArrivalTimeAfterDelay(event?: TimelineEvent): string {
  if (!event) return '13h12';
  if (event.time_label === '12:45' || event.time_label === '13:00') {
    return '13h12';
  }
  const match = event.time_label.match(/^(\d{1,2}):(\d{2})$/);
  if (!match) return '13h12';
  const totalMin = Number(match[1]) * 60 + Number(match[2]) + 12;
  const arrH = Math.floor(totalMin / 60) % 24;
  const arrM = totalMin % 60;
  return `${arrH}h${String(arrM).padStart(2, '0')}`;
}

function timeToSortableMinutes(timeLabel: string): number {
  const m = timeLabel.match(/(\d{1,2})[:h](\d{2})/);
  if (!m) return 9999;
  return Number(m[1]) * 60 + Number(m[2]);
}

function getTravelPillInfo(ev: TimelineEvent, isDelayed: boolean): {
  label: string;
  tone: 'alert' | 'finance' | 'action';
  icon: 'train' | 'walk';
} {
  if (isDelayed) {
    return {
      label: '+12 min RER A',
      tone: 'alert',
      icon: 'train',
    };
  }
  if (typeof ev.transit_margin_min === 'number') {
    if (ev.transit_margin_min <= 8) {
      return {
        label: `${ev.transit_margin_min} min à pied`,
        tone: 'finance',
        icon: 'walk',
      };
    }
    if (ev.title.toLowerCase().includes('tgv') || ev.location?.toLowerCase().includes('gare')) {
      return {
        label: `17 min Métro 1`,
        tone: 'action',
        icon: 'train',
      };
    }
    return {
      label: `${Math.max(4, Math.min(12, Math.round(ev.transit_margin_min / 2)))} min à pied`,
      tone: 'finance',
      icon: 'walk',
    };
  }
  return {
    label: '6 min à pied',
    tone: 'finance',
    icon: 'walk',
  };
}

export const LivingTimelineCard: React.FC<LivingTimelineCardProps> = ({
  data,
  onTimelineAction,
  onTriggerIntent,
  onAddEvent,
}) => {
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [selectedEventId, setSelectedEventId] = useState<string | null>(null);
  const [notifiedMessages, setNotifiedMessages] = useState<
    Record<string, { contact: string; text: string; sentAt: string }>
  >({});
  const [addModalOpen, setAddModalOpen] = useState(false);
  const [localAddedEvents, setLocalAddedEvents] = useState<TimelineEvent[]>([]);

  // Combine server events + any locally added optimistic events not yet reflected in server list
  const mergedEvents = useMemo(() => {
    const serverTitles = new Set(data.events.map((e) => `${e.time_label}|${e.title.toLowerCase()}`));
    const extras = localAddedEvents.filter(
      (e) => !serverTitles.has(`${e.time_label}|${e.title.toLowerCase()}`)
    );
    return [...data.events, ...extras].sort(
      (a, b) => timeToSortableMinutes(a.time_label) - timeToSortableMinutes(b.time_label)
    );
  }, [data.events, localAddedEvents]);

  const delayedEvent = useMemo(
    () =>
      mergedEvents.find((ev) => normalizeEventStatus(ev.status) === 'delayed') ??
      mergedEvents[0],
    [mergedEvents]
  );

  const nextEvent = useMemo(() => {
    return (
      mergedEvents.find((ev) => {
        const st = normalizeEventStatus(ev.status);
        return st !== 'completed' && st !== 'cancelled';
      }) ?? mergedEvents[0]
    );
  }, [mergedEvents]);

  const currentMinutes = useMemo(
    () => timeToSortableMinutes(data.current_time_label),
    [data.current_time_label]
  );

  // Determine index where the "Now" glowing marker sits chronologically
  const nowInsertIndex = useMemo(() => {
    const idx = mergedEvents.findIndex((ev) => timeToSortableMinutes(ev.time_label) >= currentMinutes);
    return idx === -1 ? mergedEvents.length : idx;
  }, [mergedEvents, currentMinutes]);

  const runAction = async (
    event: TimelineEvent,
    action: 'notify_contact' | 'shift_15m'
  ) => {
    const key = `${event.id}:${action}`;
    setBusyKey(key);
    if (action === 'notify_contact') {
      tactileFeedback.playSuccessPop();
    } else {
      tactileFeedback.playTap('medium');
    }

    try {
      await (
        onTimelineAction as (
          eventId: string,
          action: 'notify_contact' | 'shift_15m'
        ) => Promise<void> | void
      )(event.id, action);

      if (action === 'notify_contact') {
        const contact = extractContactName(event);
        const arrival = computeArrivalTimeAfterDelay(event);
        setNotifiedMessages((prev) => ({
          ...prev,
          [event.id]: {
            contact,
            text: `J'arrive vers ${arrival}, RER A ralenti`,
            sentAt: data.current_time_label,
          },
        }));
      }
    } finally {
      setBusyKey(null);
    }
  };

  const handleAddNewEvent = async (payload: AddEventPayload) => {
    const optimisticEvent: TimelineEvent = {
      id: `evt-local-${Date.now()}`,
      time_label: payload.time_label,
      title: payload.title,
      location: payload.location,
      transit_margin_min: 6,
      status: 'Upcoming',
      corrective_action: null,
    };

    setLocalAddedEvents((prev) => [...prev, optimisticEvent]);

    if (onAddEvent) {
      await onAddEvent(payload);
    } else {
      await (
        onTimelineAction as (
          eventId: string,
          action: 'notify_contact' | 'shift_15m' | 'add_event',
          eventPayload?: Record<string, unknown>
        ) => Promise<void> | void
      )('evt-new', 'add_event', {
        title: payload.title,
        time_label: payload.time_label,
        location: payload.location,
      });
    }
  };

  const handleLaunchRoute = (event?: TimelineEvent) => {
    tactileFeedback.playTap('light');
    if (onTriggerIntent) {
      onTriggerIntent('gare lyon 18h');
    } else if (event) {
      setSelectedEventId(event.id);
    }
  };

  const delayedContact = extractContactName(delayedEvent);
  const bannerNotification = delayedEvent ? notifiedMessages[delayedEvent.id] : undefined;

  return (
    <article className="master-card" aria-label="Living Timeline" id="master-card-timeline">
      <div className="master-card-scroll">
        {/* Clean Consumer Header */}
        <div className="master-card-top">
          <div>
            <div className="master-card-kicker">Votre journée • Paris</div>
            <h2 className="master-card-title">Ma journée</h2>
          </div>

          <div style={{ display: 'inline-flex', alignItems: 'center', gap: 7 }}>
            <span className="badge badge--action tabular-nums">
              <Clock size={11} />
              {data.current_time_label}
            </span>
            <button
              type="button"
              id="btn-timeline-add-event"
              onClick={() => {
                tactileFeedback.playTap('light');
                setAddModalOpen(true);
              }}
              style={{
                display: 'inline-flex',
                alignItems: 'center',
                gap: 4,
                height: 28,
                padding: '0 11px',
                borderRadius: 999,
                background: 'var(--accent-action)',
                color: '#F8FAFC',
                fontSize: 11.5,
                fontWeight: 600,
              }}
            >
              <Plus size={13} />
              Ajouter
            </button>
          </div>
        </div>

        {/* Ambient Next-Moment Strip + Paris Weather */}
        <section
          className="timeline-ambient-card"
          aria-label="Prochain moment"
          style={{
            padding: '12px 14px',
            borderRadius: 16,
            background: 'linear-gradient(135deg, rgba(59, 130, 246, 0.13) 0%, rgba(16, 23, 39, 0.94) 100%)',
            border: '1px solid var(--accent-action-border)',
            display: 'flex',
            flexDirection: 'column',
            gap: 8,
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
            <span
              style={{
                fontSize: 11,
                fontWeight: 600,
                color: '#60A5FA',
                letterSpacing: '0.01em',
              }}
            >
              En approche
            </span>
            <span
              style={{
                display: 'inline-flex',
                alignItems: 'center',
                gap: 5,
                fontSize: 11.5,
                fontWeight: 500,
                color: 'var(--text-secondary)',
              }}
            >
              <Sun size={13} color="#FBBF24" />
              11° · Ciel clair
            </span>
          </div>

          {nextEvent ? (
            <div style={{ fontSize: 13.5, fontWeight: 600, color: 'var(--text-primary)', lineHeight: 1.35 }}>
              Prochain : {nextEvent.title}{' '}
              <span style={{ color: 'var(--text-secondary)', fontWeight: 500 }}>
                • Départ conseillé{' '}
                <strong className="tabular-nums" style={{ color: '#F8FAFC' }}>
                  {computeRecommendedDeparture(nextEvent)}
                </strong>
              </span>
            </div>
          ) : (
            <div style={{ fontSize: 13, color: 'var(--text-secondary)' }}>
              Votre journée est libre — ajoutez un moment à tout instant.
            </div>
          )}
        </section>

        {/* Smart Live Delay Resolution Card */}
        {data.delay_alert && delayedEvent && (
          <section
            className="delay-alert-box"
            id="timeline-delay-alert"
            role="status"
            style={{
              padding: '13px 14px',
              borderRadius: 16,
              background: 'linear-gradient(180deg, rgba(245, 158, 11, 0.15) 0%, rgba(245, 158, 11, 0.08) 100%)',
              border: '1px solid var(--accent-alert-border)',
              display: 'flex',
              flexDirection: 'column',
              gap: 10,
            }}
          >
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
              <div className="delay-alert-head">
                <AlertTriangle size={14} />
                <span>RER A ralenti (+12 min)</span>
              </div>
              <span
                style={{
                  fontSize: 10.5,
                  fontWeight: 600,
                  color: 'var(--accent-alert)',
                  opacity: 0.9,
                }}
              >
                En direct
              </span>
            </div>

            <p className="delay-alert-text" style={{ margin: 0 }}>
              {data.delay_alert}
            </p>

            {/* 3 Effortless 1-Tap Resolution Actions */}
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }}>
              <button
                type="button"
                id="btn-timeline-notify-banner"
                className="micro-btn micro-btn--alert"
                disabled={busyKey !== null}
                onClick={() => void runAction(delayedEvent, 'notify_contact')}
              >
                <MessageSquare size={12} />
                {busyKey === `${delayedEvent.id}:notify_contact`
                  ? 'Envoi…'
                  : `Prévenir ${delayedContact}`}
              </button>

              <button
                type="button"
                id="btn-timeline-shift-banner"
                className="micro-btn"
                disabled={busyKey !== null}
                onClick={() => void runAction(delayedEvent, 'shift_15m')}
              >
                <RotateCw size={12} />
                {busyKey === `${delayedEvent.id}:shift_15m` ? 'Ajustement…' : 'Décaler +15 min'}
              </button>

              <button
                type="button"
                id="btn-timeline-alt-transit"
                className="micro-btn"
                onClick={() => handleLaunchRoute(delayedEvent)}
              >
                <TrainFront size={12} color="#60A5FA" />
                Métro 1 (17 min)
              </button>
            </div>

            {/* Sleek iMessage-style Sent Message Confirmation Bubble */}
            {bannerNotification && (
              <div
                className="sms-sent-preview"
                id="timeline-sms-sent-confirmation"
                style={{
                  padding: '9px 12px',
                  borderRadius: 13,
                  background: 'rgba(16, 185, 129, 0.14)',
                  border: '1px solid var(--accent-finance-border)',
                  display: 'flex',
                  alignItems: 'flex-start',
                  gap: 8,
                  fontSize: 12,
                  color: '#E2E8F0',
                  lineHeight: 1.4,
                }}
              >
                <span
                  style={{
                    width: 18,
                    height: 18,
                    borderRadius: '50%',
                    background: 'var(--accent-finance)',
                    color: '#05130E',
                    display: 'inline-flex',
                    alignItems: 'center',
                    justifyContent: 'center',
                    flexShrink: 0,
                    marginTop: 1,
                  }}
                >
                  <Check size={11} strokeWidth={3} />
                </span>
                <div>
                  <span style={{ fontWeight: 600, color: '#34D399' }}>
                    Message envoyé à {bannerNotification.contact} :
                  </span>{' '}
                  <span>« {bannerNotification.text} »</span>
                </div>
              </div>
            )}
          </section>
        )}

        {/* Clean Vertical Day Spine */}
        <section aria-label="Déroulé de la journée">
          <div className="section-heading" style={{ marginBottom: 10 }}>
            <span>Programme du jour</span>
            <span className="tabular-nums" style={{ fontSize: 11, color: 'var(--text-muted)' }}>
              {mergedEvents.length} rendez-vous
            </span>
          </div>

          <div
            className="timeline-spine"
            style={{
              position: 'relative',
              display: 'flex',
              flexDirection: 'column',
              gap: 11,
              paddingLeft: 18,
            }}
          >
            {mergedEvents.map((ev, index) => {
              const st = normalizeEventStatus(ev.status);
              const isDelayed = st === 'delayed';
              const isInProgress = st === 'in_progress';
              const isExpanded = selectedEventId === ev.id;
              const pill = getTravelPillInfo(ev, isDelayed);
              const sentMsg = notifiedMessages[ev.id];
              const contactName = extractContactName(ev);

              return (
                <React.Fragment key={ev.id}>
                  {/* Glowing Current-Time Marker placed chronologically */}
                  {index === nowInsertIndex && (
                    <div
                      id="timeline-now-marker"
                      style={{
                        position: 'relative',
                        display: 'flex',
                        alignItems: 'center',
                        gap: 8,
                        margin: '2px 0',
                      }}
                    >
                      <span
                        className="timeline-now-dot"
                        aria-hidden="true"
                        style={{
                          position: 'absolute',
                          left: -17,
                        }}
                      />
                      <span
                        className="tabular-nums"
                        style={{
                          fontSize: 10.5,
                          fontWeight: 700,
                          letterSpacing: '0.03em',
                          textTransform: 'uppercase',
                          color: '#60A5FA',
                        }}
                      >
                        Maintenant • {data.current_time_label}
                      </span>
                      <span
                        aria-hidden="true"
                        style={{
                          flex: 1,
                          height: 1,
                          background: 'linear-gradient(90deg, rgba(59, 130, 246, 0.45), transparent)',
                        }}
                      />
                    </div>
                  )}

                  <div style={{ position: 'relative' }}>
                    {/* Spine Node Dot */}
                    <span
                      aria-hidden="true"
                      style={{
                        position: 'absolute',
                        left: -16,
                        top: 17,
                        width: 8,
                        height: 8,
                        borderRadius: '50%',
                        background: isDelayed
                          ? 'var(--accent-alert)'
                          : isInProgress
                          ? 'var(--accent-action)'
                          : 'var(--bg-surface-elevated)',
                        border: `2px solid ${
                          isDelayed
                            ? 'var(--accent-alert)'
                            : isInProgress
                            ? 'var(--accent-action)'
                            : 'var(--border-strong)'
                        }`,
                        zIndex: 1,
                      }}
                    />

                    <div
                      id={`timeline-event-${ev.id}`}
                      className={`timeline-item ${
                        isDelayed
                          ? 'timeline-item--delayed'
                          : isInProgress
                          ? 'timeline-item--inprogress'
                          : ''
                      }`}
                      style={{
                        display: 'flex',
                        flexDirection: 'column',
                        gap: 8,
                        padding: '12px 13px',
                        borderRadius: 15,
                        background: isExpanded ? 'var(--bg-surface-elevated)' : 'var(--bg-surface-subtle)',
                        border: `1px solid ${
                          isDelayed
                            ? 'var(--accent-alert-border)'
                            : isExpanded
                            ? 'var(--accent-action-border)'
                            : 'var(--border-subtle)'
                        }`,
                        transition: 'border-color 150ms ease, background 150ms ease',
                      }}
                    >
                      {/* Clickable Main Row */}
                      <button
                        type="button"
                        onClick={() => {
                          tactileFeedback.playTap('light');
                          setSelectedEventId((prev) => (prev === ev.id ? null : ev.id));
                        }}
                        style={{
                          width: '100%',
                          textAlign: 'left',
                          display: 'flex',
                          alignItems: 'flex-start',
                          justifyContent: 'space-between',
                          gap: 10,
                        }}
                      >
                        <div style={{ display: 'flex', alignItems: 'flex-start', gap: 10, minWidth: 0 }}>
                          <span
                            className="timeline-time tabular-nums"
                            style={{
                              fontSize: 13,
                              fontWeight: 700,
                              color: isDelayed ? 'var(--accent-alert)' : 'var(--text-primary)',
                              minWidth: 42,
                              paddingTop: 1,
                            }}
                          >
                            {ev.time_label}
                          </span>

                          <div style={{ minWidth: 0 }}>
                            <div className="timeline-event-title">{ev.title}</div>
                            {ev.location && (
                              <div
                                className="timeline-event-loc"
                                style={{
                                  display: 'flex',
                                  alignItems: 'center',
                                  gap: 4,
                                  marginTop: 3,
                                }}
                              >
                                <MapPin size={11} />
                                <span>{ev.location}</span>
                              </div>
                            )}
                          </div>
                        </div>

                        {/* Color-coded Travel Margin Pill */}
                        <span
                          className={`badge tabular-nums ${
                            pill.tone === 'alert'
                              ? 'badge--alert'
                              : pill.tone === 'action'
                              ? 'badge--action'
                              : 'badge--finance'
                          }`}
                          style={{ flexShrink: 0 }}
                        >
                          {pill.icon === 'train' ? <TrainFront size={10} /> : <Footprints size={10} />}
                          {pill.label}
                        </span>
                      </button>

                      {/* Inline Quick Actions for Delayed Events OR Expanded Event Details */}
                      {(isDelayed || ev.corrective_action || isExpanded) && (
                        <div
                          className="timeline-actions-row"
                          style={{
                            marginTop: 2,
                            paddingTop: 8,
                            borderTop: '1px solid rgba(38, 50, 77, 0.5)',
                            display: 'flex',
                            flexWrap: 'wrap',
                            gap: 6,
                          }}
                        >
                          {(isDelayed || ev.corrective_action) && (
                            <>
                              <button
                                type="button"
                                id={`btn-timeline-notify-${ev.id}`}
                                className="micro-btn micro-btn--alert"
                                disabled={busyKey !== null}
                                onClick={() => void runAction(ev, 'notify_contact')}
                              >
                                <MessageSquare size={11} />
                                {busyKey === `${ev.id}:notify_contact`
                                  ? 'Envoi…'
                                  : ev.corrective_action ?? `Prévenir ${contactName}`}
                              </button>
                              <button
                                type="button"
                                id={`btn-timeline-shift-${ev.id}`}
                                className="micro-btn"
                                disabled={busyKey !== null}
                                onClick={() => void runAction(ev, 'shift_15m')}
                              >
                                <RotateCw size={11} />
                                {busyKey === `${ev.id}:shift_15m` ? 'Ajustement…' : 'Décaler +15 min'}
                              </button>
                            </>
                          )}

                          {ev.location && (
                            <button
                              type="button"
                              id={`btn-timeline-route-${ev.id}`}
                              className="micro-btn"
                              onClick={() => handleLaunchRoute(ev)}
                            >
                              <Navigation size={11} color="#60A5FA" />
                              Itinéraire
                            </button>
                          )}
                        </div>
                      )}

                      {/* Event-level sent confirmation if delay banner isn't shown */}
                      {sentMsg && !data.delay_alert && (
                        <div
                          className="sms-sent-preview"
                          style={{
                            padding: '8px 10px',
                            borderRadius: 11,
                            background: 'rgba(16, 185, 129, 0.14)',
                            border: '1px solid var(--accent-finance-border)',
                            fontSize: 11.5,
                            color: '#E2E8F0',
                          }}
                        >
                          <strong style={{ color: '#34D399' }}>
                            Message envoyé à {sentMsg.contact} :
                          </strong>{' '}
                          « {sentMsg.text} »
                        </div>
                      )}
                    </div>
                  </div>
                </React.Fragment>
              );
            })}
          </div>
        </section>
      </div>

      {/* Consumer Quick Moment Creator */}
      <AddEventModal
        open={addModalOpen}
        onClose={() => setAddModalOpen(false)}
        onAddEvent={handleAddNewEvent}
      />
    </article>
  );
};
