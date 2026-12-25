import React, { useEffect, useState } from 'react';
import {
  Blocks,
  Briefcase,
  Check,
  ChevronRight,
  Fingerprint,
  Home,
  LayoutGrid,
  Maximize2,
  ShieldCheck,
  Sliders,
  Sparkles,
  X,
} from 'lucide-react';
import { formatMinorCurrency } from '../../lib/format';
import { tactileFeedback } from '../../lib/haptics';
import type { AuthUserProfileDto } from './AuthAccountSheet';

export interface ProfilePreferencesPayload {
  dietary: string[];
  lunch_budget_minor: number;
  monthly_budget_minor: number;
  home_address: string;
  work_address: string;
}

export interface ProfileSettingsSheetProps {
  open: boolean;
  onClose: () => void;
  preferences: Record<string, unknown>;
  onSavePreferences: (prefs: ProfilePreferencesPayload) => void | Promise<void>;
  onOpenInspector?: () => void;
  onOpenAuth?: () => void;
  onOpenConnectedApps?: () => void;
  onOpenAutonomy?: () => void;
  authUser?: AuthUserProfileDto | null;
  connectedAppsCount?: number;
  pendingPermissionsCount?: number;
  layoutMode?: 'compact' | 'wide';
  onToggleLayout?: () => void;
  isLiveBackend: boolean;
}

const DIETARY_OPTIONS = [
  'Végétarien',
  'Sans arachides',
  'Sans gluten',
  'Végan',
  'Halal',
  'Rapide < 10 min',
] as const;

function normalizeDietaryList(raw: unknown): string[] {
  if (!Array.isArray(raw)) return ['Végétarien', 'Sans arachides'];
  const normalized = new Set<string>();
  for (const item of raw) {
    if (typeof item !== 'string') continue;
    const clean = item.toLowerCase().replace(/[-_]+/g, ' ').trim();
    if (clean.includes('végétarien') || clean.includes('vegetarien')) {
      normalized.add('Végétarien');
    } else if (clean.includes('arachide')) {
      normalized.add('Sans arachides');
    } else if (clean.includes('gluten')) {
      normalized.add('Sans gluten');
    } else if (clean.includes('végan') || clean.includes('vegan')) {
      normalized.add('Végan');
    } else if (clean.includes('halal')) {
      normalized.add('Halal');
    } else if (clean.includes('rapide') || clean.includes('10 min')) {
      normalized.add('Rapide < 10 min');
    }
  }
  return Array.from(normalized);
}

function readNumberPref(prefs: Record<string, unknown>, key: string, fallback: number, min: number, max: number): number {
  const val = prefs[key];
  if (typeof val === 'number' && Number.isFinite(val)) {
    return Math.min(max, Math.max(min, Math.round(val)));
  }
  return fallback;
}

function readStringPref(prefs: Record<string, unknown>, key: string, fallback: string): string {
  const val = prefs[key];
  return typeof val === 'string' && val.trim().length > 0 ? val : fallback;
}

function formatRegionLabel(region?: string | null, currency?: string | null): string {
  const cur = currency || 'EUR';
  switch (region) {
    case 'us-east-virginia':
      return `Amérique (${cur})`;
    case 'ap-northeast-tokyo':
      return `Asie (${cur})`;
    case 'af-west-dakar':
      return `Afrique (${cur})`;
    case 'eu-west-paris':
    default:
      return `Europe (${cur})`;
  }
}

function formatCityLabel(region?: string | null): string {
  switch (region) {
    case 'us-east-virginia':
      return 'New York';
    case 'ap-northeast-tokyo':
      return 'Tokyo';
    case 'af-west-dakar':
      return 'Dakar';
    case 'eu-west-paris':
    default:
      return 'Paris';
  }
}

function computeInitials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return 'AM';
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return `${parts[0][0] ?? ''}${parts[parts.length - 1][0] ?? ''}`.toUpperCase();
}

export const ProfileSettingsSheet: React.FC<ProfileSettingsSheetProps> = ({
  open,
  onClose,
  preferences,
  onSavePreferences,
  onOpenInspector,
  onOpenAuth,
  onOpenConnectedApps,
  onOpenAutonomy,
  authUser = null,
  connectedAppsCount = 0,
  pendingPermissionsCount = 0,
  layoutMode = 'compact',
  onToggleLayout,
  isLiveBackend,
}) => {
  const [dietary, setDietary] = useState<string[]>(() => normalizeDietaryList(preferences.dietary));
  const [lunchBudgetMinor, setLunchBudgetMinor] = useState<number>(() =>
    readNumberPref(preferences, 'lunch_budget_minor', 1800, 1000, 3500)
  );
  const [monthlyBudgetMinor, setMonthlyBudgetMinor] = useState<number>(() =>
    readNumberPref(preferences, 'monthly_budget_minor', 150000, 80000, 350000)
  );
  const [homeAddress, setHomeAddress] = useState<string>(() =>
    readStringPref(preferences, 'home_address', '14 Rue de Turenne, Paris 4e')
  );
  const [workAddress, setWorkAddress] = useState<string>(() =>
    readStringPref(preferences, 'work_address', 'Station F, Paris 13e')
  );
  const [saving, setSaving] = useState(false);
  const [savedBanner, setSavedBanner] = useState(false);

  // Sync local form state whenever sheet opens or preferences prop updates
  useEffect(() => {
    if (!open) return;
    setDietary(normalizeDietaryList(preferences.dietary));
    setLunchBudgetMinor(readNumberPref(preferences, 'lunch_budget_minor', 1800, 1000, 3500));
    setMonthlyBudgetMinor(readNumberPref(preferences, 'monthly_budget_minor', 150000, 80000, 350000));
    setHomeAddress(readStringPref(preferences, 'home_address', '14 Rue de Turenne, Paris 4e'));
    setWorkAddress(readStringPref(preferences, 'work_address', 'Station F, Paris 13e'));
    setSavedBanner(false);
  }, [open, preferences]);

  // Close on Escape
  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  const toggleDietary = (tag: string) => {
    setSavedBanner(false);
    setDietary((prev) => (prev.includes(tag) ? prev.filter((item) => item !== tag) : [...prev, tag]));
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      await onSavePreferences({
        dietary,
        lunch_budget_minor: lunchBudgetMinor,
        monthly_budget_minor: monthlyBudgetMinor,
        home_address: homeAddress.trim() || '14 Rue de Turenne, Paris 4e',
        work_address: workAddress.trim() || 'Station F, Paris 13e',
      });
      tactileFeedback.playSettledChime();
      setSavedBanner(true);
    } finally {
      setSaving(false);
    }
  };

  const lunchPct = ((lunchBudgetMinor - 1000) / (3500 - 1000)) * 100;
  const monthlyPct = ((monthlyBudgetMinor - 80000) / (350000 - 80000)) * 100;
  const dailyAllowance = Math.round(monthlyBudgetMinor / 3000);

  return (
    <div
      className="sheet-backdrop"
      id="profile-settings-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Profil et préférences"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      style={{
        position: 'absolute',
        inset: 0,
        zIndex: 58,
        background: 'rgba(5, 8, 17, 0.8)',
        backdropFilter: 'blur(10px)',
        display: 'flex',
        flexDirection: 'column',
        justifyContent: 'flex-end',
      }}
    >
      <div
        className="liquid-sheet profile-sheet"
        id="profile-settings-sheet"
        style={{
          width: '100%',
          maxHeight: '90%',
          background: '#0F1627',
          borderTop: '1px solid #26324D',
          borderTopLeftRadius: 24,
          borderTopRightRadius: 24,
          boxShadow: '0 -18px 48px rgba(2, 6, 18, 0.72)',
          display: 'flex',
          flexDirection: 'column',
          overflow: 'hidden',
        }}
      >
        {/* Drag Handle */}
        <div
          style={{
            display: 'flex',
            justifyContent: 'center',
            paddingTop: 10,
            paddingBottom: 4,
            flexShrink: 0,
          }}
          aria-hidden="true"
        >
          <span
            style={{
              width: 38,
              height: 4,
              borderRadius: 999,
              background: '#26324D',
            }}
          />
        </div>

        {/* Scrollable Content */}
        <form
          onSubmit={handleSave}
          style={{
            flex: 1,
            minHeight: 0,
            overflowY: 'auto',
            padding: '8px 18px 22px',
            display: 'flex',
            flexDirection: 'column',
            gap: 18,
          }}
        >
          {/* User Identity Header */}
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
              <div
                style={{
                  width: 46,
                  height: 46,
                  borderRadius: 15,
                  background: 'linear-gradient(145deg, #1E3A8A 0%, #3B82F6 100%)',
                  border: '1px solid rgba(147, 197, 253, 0.35)',
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  fontSize: 16,
                  fontWeight: 700,
                  color: '#F8FAFC',
                  letterSpacing: '-0.02em',
                  flexShrink: 0,
                }}
              >
                {computeInitials(authUser?.display_name ?? readStringPref(preferences, 'display_name', 'Alex Moreau'))}
              </div>
              <div>
                <div style={{ fontSize: 16.5, fontWeight: 700, color: '#F8FAFC', letterSpacing: '-0.02em' }}>
                  {authUser?.display_name ?? readStringPref(preferences, 'display_name', 'Alex Moreau')}
                </div>
                <div
                  style={{
                    marginTop: 2,
                    display: 'flex',
                    alignItems: 'center',
                    gap: 6,
                    fontSize: 12,
                    color: '#94A3B8',
                  }}
                >
                  <span>
                    {authUser?.tier ? `Qelya ${authUser.tier}` : 'Qelya Pro'} • {formatCityLabel(authUser?.data_region)}
                  </span>
                  <span style={{ opacity: 0.45 }}>·</span>
                  <span
                    style={{
                      display: 'inline-flex',
                      alignItems: 'center',
                      gap: 4,
                      color: isLiveBackend ? '#10B981' : '#94A3B8',
                      fontSize: 11,
                      fontWeight: 600,
                    }}
                  >
                    <span
                      style={{
                        width: 6,
                        height: 6,
                        borderRadius: 999,
                        background: isLiveBackend ? '#10B981' : '#64748B',
                      }}
                    />
                    {isLiveBackend ? 'Synchronisé' : 'Mode hors ligne'}
                  </span>
                </div>
              </div>
            </div>

            <button
              type="button"
              id="btn-close-profile-sheet"
              aria-label="Fermer le profil"
              onClick={onClose}
              style={{
                width: 32,
                height: 32,
                borderRadius: 999,
                background: '#151D2F',
                border: '1px solid #26324D',
                color: '#94A3B8',
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                cursor: 'pointer',
              }}
            >
              <X size={15} />
            </button>
          </div>

          {/* Account, Passkeys & Region Security Tile + Ecosystem Hub Shortcuts */}
          {(onOpenAuth || onOpenConnectedApps || onOpenAutonomy) && (
            <section style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              {onOpenAuth && (
                <button
                  type="button"
                  id="btn-profile-open-auth"
                  onClick={() => {
                    tactileFeedback.playTap('light');
                    onClose();
                    onOpenAuth();
                  }}
                  style={{
                    width: '100%',
                    padding: '12px 14px',
                    borderRadius: 15,
                    background: 'linear-gradient(155deg, rgba(59, 130, 246, 0.12) 0%, #151D2F 68%)',
                    border: '1px solid rgba(59, 130, 246, 0.32)',
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: 10,
                    textAlign: 'left',
                    cursor: 'pointer',
                    transition: 'border-color 140ms ease, background 140ms ease',
                  }}
                >
                  <div style={{ display: 'flex', alignItems: 'center', gap: 11, minWidth: 0 }}>
                    <div
                      style={{
                        width: 34,
                        height: 34,
                        borderRadius: 11,
                        background: 'rgba(59, 130, 246, 0.16)',
                        border: '1px solid rgba(59, 130, 246, 0.36)',
                        color: '#60A5FA',
                        display: 'flex',
                        alignItems: 'center',
                        justifyContent: 'center',
                        flexShrink: 0,
                      }}
                    >
                      <Fingerprint size={17} />
                    </div>
                    <div style={{ minWidth: 0 }}>
                      <div style={{ fontSize: 13, fontWeight: 650, color: '#F8FAFC', letterSpacing: '-0.01em' }}>
                        Compte, Passkeys &amp; Région
                      </div>
                      <div
                        style={{
                          marginTop: 2,
                          fontSize: 11.5,
                          color: '#94A3B8',
                          overflow: 'hidden',
                          textOverflow: 'ellipsis',
                          whiteSpace: 'nowrap',
                        }}
                      >
                        {authUser?.email ?? 'alex@qelya.app'} •{' '}
                        {formatRegionLabel(authUser?.data_region, authUser?.currency)}
                      </div>
                    </div>
                  </div>
                  <ChevronRight size={16} color="#94A3B8" style={{ flexShrink: 0 }} />
                </button>
              )}

              {(onOpenConnectedApps || onOpenAutonomy) && (
                <div
                  style={{
                    display: 'grid',
                    gridTemplateColumns:
                      onOpenConnectedApps && onOpenAutonomy
                        ? 'repeat(2, minmax(0, 1fr))'
                        : 'minmax(0, 1fr)',
                    gap: 8,
                  }}
                >
                  {onOpenConnectedApps && (
                    <button
                      type="button"
                      id="btn-profile-open-apps"
                      onClick={() => {
                        tactileFeedback.playTap('light');
                        onClose();
                        onOpenConnectedApps();
                      }}
                      style={{
                        padding: '10px 12px',
                        borderRadius: 13,
                        background: '#151D2F',
                        border: '1px solid #26324D',
                        display: 'flex',
                        alignItems: 'center',
                        justifyContent: 'space-between',
                        gap: 8,
                        textAlign: 'left',
                        cursor: 'pointer',
                      }}
                    >
                      <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
                        <Blocks size={15} color="#60A5FA" style={{ flexShrink: 0 }} />
                        <div style={{ minWidth: 0 }}>
                          <div style={{ fontSize: 12, fontWeight: 600, color: '#F8FAFC' }}>
                            Apps connectées
                          </div>
                          <div className="tabular-nums" style={{ fontSize: 10.5, color: '#94A3B8' }}>
                            {connectedAppsCount} actives
                          </div>
                        </div>
                      </div>
                      <ChevronRight size={14} color="#64748B" style={{ flexShrink: 0 }} />
                    </button>
                  )}

                  {onOpenAutonomy && (
                    <button
                      type="button"
                      id="btn-profile-open-autonomy"
                      onClick={() => {
                        tactileFeedback.playTap('light');
                        onClose();
                        onOpenAutonomy();
                      }}
                      style={{
                        padding: '10px 12px',
                        borderRadius: 13,
                        background: '#151D2F',
                        border:
                          pendingPermissionsCount > 0
                            ? '1px solid rgba(245, 158, 11, 0.42)'
                            : '1px solid #26324D',
                        display: 'flex',
                        alignItems: 'center',
                        justifyContent: 'space-between',
                        gap: 8,
                        textAlign: 'left',
                        cursor: 'pointer',
                      }}
                    >
                      <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
                        <Sliders
                          size={15}
                          color={pendingPermissionsCount > 0 ? '#FBBF24' : '#34D399'}
                          style={{ flexShrink: 0 }}
                        />
                        <div style={{ minWidth: 0 }}>
                          <div style={{ fontSize: 12, fontWeight: 600, color: '#F8FAFC' }}>
                            Autonomie IA
                          </div>
                          <div
                            className="tabular-nums"
                            style={{
                              fontSize: 10.5,
                              color: pendingPermissionsCount > 0 ? '#FBBF24' : '#94A3B8',
                            }}
                          >
                            {pendingPermissionsCount > 0
                              ? `${pendingPermissionsCount} en attente`
                              : 'Contrôle actif'}
                          </div>
                        </div>
                      </div>
                      <ChevronRight size={14} color="#64748B" style={{ flexShrink: 0 }} />
                    </button>
                  )}
                </div>
              )}
            </section>
          )}

          {/* Dietary Preferences */}
          <section style={{ display: 'flex', flexDirection: 'column', gap: 9 }}>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              <span style={{ fontSize: 12.5, fontWeight: 600, color: '#F8FAFC' }}>
                Préférences alimentaires
              </span>
              <span style={{ fontSize: 11, color: '#64748B' }}>
                Utilisées pour filtrer les menus
              </span>
            </div>

            <div
              className="pref-chip-grid"
              style={{
                display: 'flex',
                flexWrap: 'wrap',
                gap: 7,
              }}
            >
              {DIETARY_OPTIONS.map((tag) => {
                const active = dietary.includes(tag);
                return (
                  <button
                    key={tag}
                    type="button"
                    className={`pref-chip ${active ? 'is-active' : ''}`}
                    aria-pressed={active}
                    onClick={() => toggleDietary(tag)}
                    style={{
                      display: 'inline-flex',
                      alignItems: 'center',
                      gap: 5,
                      height: 32,
                      padding: '0 12px',
                      borderRadius: 999,
                      background: active ? 'rgba(59, 130, 246, 0.18)' : '#151D2F',
                      border: `1px solid ${active ? '#3B82F6' : '#26324D'}`,
                      color: active ? '#F8FAFC' : '#94A3B8',
                      fontSize: 12,
                      fontWeight: 600,
                      cursor: 'pointer',
                      transition: 'all 140ms ease',
                    }}
                  >
                    {active && <Check size={12} color="#3B82F6" strokeWidth={3} />}
                    <span>{tag}</span>
                  </button>
                );
              })}
            </div>
          </section>

          {/* Budgets Sliders */}
          <section
            style={{
              padding: 14,
              borderRadius: 16,
              background: '#151D2F',
              border: '1px solid #26324D',
              display: 'flex',
              flexDirection: 'column',
              gap: 16,
            }}
          >
            {/* Lunch Budget Slider */}
            <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              <div style={{ display: 'flex', alignItems: 'baseline', justifyContent: 'space-between' }}>
                <label htmlFor="slider-lunch-budget" style={{ fontSize: 12.5, fontWeight: 600, color: '#F8FAFC' }}>
                  Budget déjeuner habituel
                </label>
                <span className="tabular-nums" style={{ fontSize: 14, fontWeight: 700, color: '#10B981' }}>
                  {formatMinorCurrency(lunchBudgetMinor, 'EUR')}
                </span>
              </div>
              <input
                id="slider-lunch-budget"
                type="range"
                className="liquid-slider"
                min={1000}
                max={3500}
                step={100}
                value={lunchBudgetMinor}
                onChange={(e) => {
                  setSavedBanner(false);
                  setLunchBudgetMinor(Number(e.target.value));
                }}
                style={{
                  width: '100%',
                  accentColor: '#3B82F6',
                  background: `linear-gradient(to right, #3B82F6 0%, #3B82F6 ${lunchPct}%, #0A0F1D ${lunchPct}%, #0A0F1D 100%)`,
                  height: 6,
                  borderRadius: 999,
                  cursor: 'pointer',
                }}
              />
              <div
                className="tabular-nums"
                style={{ display: 'flex', justifyContent: 'space-between', fontSize: 10.5, color: '#64748B' }}
              >
                <span>10 €</span>
                <span>35 €</span>
              </div>
            </div>

            <div style={{ height: 1, background: 'rgba(38, 50, 77, 0.7)' }} />

            {/* Monthly Target Budget Slider */}
            <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              <div style={{ display: 'flex', alignItems: 'baseline', justifyContent: 'space-between' }}>
                <label htmlFor="slider-monthly-budget" style={{ fontSize: 12.5, fontWeight: 600, color: '#F8FAFC' }}>
                  Budget mensuel cible
                </label>
                <div style={{ textAlign: 'right' }}>
                  <span className="tabular-nums" style={{ fontSize: 14, fontWeight: 700, color: '#F8FAFC' }}>
                    {formatMinorCurrency(monthlyBudgetMinor, 'EUR').replace(',00', '')}
                  </span>
                  <span className="tabular-nums" style={{ fontSize: 11, color: '#94A3B8', marginLeft: 6 }}>
                    (~{dailyAllowance} €/j)
                  </span>
                </div>
              </div>
              <input
                id="slider-monthly-budget"
                type="range"
                className="liquid-slider"
                min={80000}
                max={350000}
                step={5000}
                value={monthlyBudgetMinor}
                onChange={(e) => {
                  setSavedBanner(false);
                  setMonthlyBudgetMinor(Number(e.target.value));
                }}
                style={{
                  width: '100%',
                  accentColor: '#10B981',
                  background: `linear-gradient(to right, #10B981 0%, #10B981 ${monthlyPct}%, #0A0F1D ${monthlyPct}%, #0A0F1D 100%)`,
                  height: 6,
                  borderRadius: 999,
                  cursor: 'pointer',
                }}
              />
              <div
                className="tabular-nums"
                style={{ display: 'flex', justifyContent: 'space-between', fontSize: 10.5, color: '#64748B' }}
              >
                <span>800 €</span>
                <span>3 500 €</span>
              </div>
            </div>
          </section>

          {/* Saved Addresses */}
          <section style={{ display: 'flex', flexDirection: 'column', gap: 9 }}>
            <span style={{ fontSize: 12.5, fontWeight: 600, color: '#F8FAFC' }}>
              Adresses enregistrées
            </span>

            <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              <label
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  gap: 10,
                  padding: '0 12px',
                  height: 40,
                  borderRadius: 12,
                  background: '#151D2F',
                  border: '1px solid #26324D',
                }}
              >
                <Home size={14} color="#3B82F6" style={{ flexShrink: 0 }} />
                <span style={{ fontSize: 11.5, color: '#94A3B8', width: 46, flexShrink: 0 }}>Maison</span>
                <input
                  type="text"
                  id="input-home-address"
                  value={homeAddress}
                  onChange={(e) => {
                    setSavedBanner(false);
                    setHomeAddress(e.target.value);
                  }}
                  style={{
                    flex: 1,
                    minWidth: 0,
                    background: 'transparent',
                    border: 'none',
                    color: '#F8FAFC',
                    fontSize: 12.5,
                    outline: 'none',
                  }}
                />
              </label>

              <label
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  gap: 10,
                  padding: '0 12px',
                  height: 40,
                  borderRadius: 12,
                  background: '#151D2F',
                  border: '1px solid #26324D',
                }}
              >
                <Briefcase size={14} color="#10B981" style={{ flexShrink: 0 }} />
                <span style={{ fontSize: 11.5, color: '#94A3B8', width: 46, flexShrink: 0 }}>Travail</span>
                <input
                  type="text"
                  id="input-work-address"
                  value={workAddress}
                  onChange={(e) => {
                    setSavedBanner(false);
                    setWorkAddress(e.target.value);
                  }}
                  style={{
                    flex: 1,
                    minWidth: 0,
                    background: 'transparent',
                    border: 'none',
                    color: '#F8FAFC',
                    fontSize: 12.5,
                    outline: 'none',
                  }}
                />
              </label>
            </div>
          </section>

          {/* Display Format Toggle */}
          {onToggleLayout && (
            <section style={{ display: 'flex', flexDirection: 'column', gap: 9 }}>
              <span style={{ fontSize: 12.5, fontWeight: 600, color: '#F8FAFC' }}>Affichage</span>
              <div
                style={{
                  display: 'grid',
                  gridTemplateColumns: 'repeat(2, minmax(0, 1fr))',
                  gap: 8,
                  padding: 4,
                  borderRadius: 13,
                  background: '#0A0F1D',
                  border: '1px solid #26324D',
                }}
              >
                <button
                  type="button"
                  id="btn-layout-compact"
                  onClick={() => {
                    if (layoutMode !== 'compact') onToggleLayout();
                  }}
                  style={{
                    height: 34,
                    borderRadius: 9,
                    display: 'inline-flex',
                    alignItems: 'center',
                    justifyContent: 'center',
                    gap: 6,
                    fontSize: 12,
                    fontWeight: 600,
                    cursor: 'pointer',
                    background: layoutMode === 'compact' ? '#151D2F' : 'transparent',
                    border: `1px solid ${layoutMode === 'compact' ? '#334366' : 'transparent'}`,
                    color: layoutMode === 'compact' ? '#F8FAFC' : '#94A3B8',
                  }}
                >
                  <LayoutGrid size={13} />
                  <span>Format Compact</span>
                </button>

                <button
                  type="button"
                  id="btn-layout-wide"
                  onClick={() => {
                    if (layoutMode !== 'wide') onToggleLayout();
                  }}
                  style={{
                    height: 34,
                    borderRadius: 9,
                    display: 'inline-flex',
                    alignItems: 'center',
                    justifyContent: 'center',
                    gap: 6,
                    fontSize: 12,
                    fontWeight: 600,
                    cursor: 'pointer',
                    background: layoutMode === 'wide' ? '#151D2F' : 'transparent',
                    border: `1px solid ${layoutMode === 'wide' ? '#334366' : 'transparent'}`,
                    color: layoutMode === 'wide' ? '#F8FAFC' : '#94A3B8',
                  }}
                >
                  <Maximize2 size={13} />
                  <span>Format Large</span>
                </button>
              </div>
            </section>
          )}

          {/* Consumer Security & Privacy Reassurance */}
          <section
            style={{
              padding: '12px 13px',
              borderRadius: 14,
              background: 'rgba(16, 185, 129, 0.08)',
              border: '1px solid rgba(16, 185, 129, 0.28)',
              display: 'flex',
              alignItems: 'flex-start',
              gap: 10,
            }}
          >
            <ShieldCheck size={17} color="#10B981" style={{ flexShrink: 0, marginTop: 1 }} />
            <div>
              <div style={{ fontSize: 12.5, fontWeight: 600, color: '#F8FAFC' }}>
                Sécurité &amp; Confidentialité
              </div>
              <p style={{ marginTop: 2, fontSize: 11.5, color: '#94A3B8', lineHeight: 1.45 }}>
                Paiements protégés par biométrie matérielle • Données chiffrées sur l’appareil
              </p>
            </div>
          </section>

          {/* Primary Save CTA */}
          <button
            type="submit"
            id="btn-save-preferences"
            disabled={saving}
            style={{
              height: 44,
              borderRadius: 14,
              background: savedBanner ? '#10B981' : '#3B82F6',
              color: savedBanner ? '#05130E' : '#F8FAFC',
              fontSize: 13.5,
              fontWeight: 600,
              border: 'none',
              display: 'inline-flex',
              alignItems: 'center',
              justifyContent: 'center',
              gap: 7,
              cursor: saving ? 'wait' : 'pointer',
              transition: 'background 180ms ease, transform 120ms ease',
            }}
          >
            {savedBanner ? (
              <>
                <Check size={15} strokeWidth={3} />
                <span>Préférences enregistrées</span>
              </>
            ) : (
              <>
                <Sparkles size={14} />
                <span>{saving ? 'Enregistrement…' : 'Enregistrer mes préférences'}</span>
              </>
            )}
          </button>

          {/* Subtle Bottom Advanced Technical Diagnostic Link */}
          {onOpenInspector && (
            <div style={{ display: 'flex', justifyContent: 'center', paddingTop: 2 }}>
              <button
                type="button"
                id="btn-open-advanced-inspector"
                onClick={() => {
                  onClose();
                  onOpenInspector();
                }}
                style={{
                  display: 'inline-flex',
                  alignItems: 'center',
                  gap: 3,
                  background: 'transparent',
                  border: 'none',
                  color: '#64748B',
                  fontSize: 11,
                  fontWeight: 500,
                  cursor: 'pointer',
                  padding: '4px 8px',
                }}
              >
                <span>Diagnostic technique avancé</span>
                <ChevronRight size={12} />
              </button>
            </div>
          )}
        </form>
      </div>
    </div>
  );
};
