import React, { useEffect, useMemo, useState } from 'react';
import { createPortal } from 'react-dom';
import {
  AlertCircle,
  ArrowLeft,
  Check,
  Eye,
  EyeOff,
  Fingerprint,
  Globe,
  KeyRound,
  Laptop,
  Loader2,
  LogOut,
  Plus,
  ShieldCheck,
  Smartphone,
  UserPlus,
  X,
} from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';

/**
 * Matches Rust `liquid_auth::UserProfile`.
 */
export interface AuthUserProfileDto {
  user_id: string;
  email: string;
  display_name: string;
  data_region: string;
  compliance_framework: string;
  locale: string;
  currency: string;
  tier: string;
  passkey_count: number;
  active_session_count: number;
  created_at?: string;
  updated_at?: string;
}

/**
 * Matches Rust `liquid_auth::PasskeyRecord`.
 */
export interface PasskeyRecordDto {
  credential_id: string;
  user_id: string;
  device_name: string;
  public_key_cose_b64?: string;
  sign_count: number;
  transports?: string[];
  created_at?: string;
  last_used_at?: string | null;
  revoked_at?: string | null;
}

/**
 * Matches Rust `liquid_auth::SessionRecord`.
 */
export interface SessionRecordDto {
  session_id: string;
  user_id: string;
  device_label: string;
  auth_method: string;
  data_region: string;
  created_at?: string;
  last_seen_at?: string;
  expires_at?: string;
  revoked_at?: string | null;
  is_active: boolean;
}

export interface AuthRegionOption {
  data_region: 'eu-west-paris' | 'us-east-virginia' | 'ap-northeast-tokyo' | 'af-west-dakar';
  title: string;
  meta: string;
  locale: string;
  currency: string;
  complianceLabel: string;
}

export interface AuthLoginPayload {
  email: string;
  password: string;
  device_label?: string;
}

export interface AuthRegisterPayload {
  email: string;
  password: string;
  display_name: string;
  data_region: string;
  locale: string;
  currency: string;
}

export interface AuthUpdateRegionPayload {
  data_region: string;
  locale: string;
  currency: string;
}

export interface AuthAccountSheetProps {
  open: boolean;
  onClose: () => void;
  user: AuthUserProfileDto | null;
  passkeys: PasskeyRecordDto[];
  sessions: SessionRecordDto[];
  currentSessionId?: string | null;
  onLogin: (payload: AuthLoginPayload) => void | Promise<void>;
  onRegister: (payload: AuthRegisterPayload) => void | Promise<void>;
  onPasskeyLogin: (email?: string) => void | Promise<void>;
  onRegisterPasskey: (deviceName: string) => void | Promise<void>;
  onUpdateRegion: (payload: AuthUpdateRegionPayload) => void | Promise<void>;
  onRevokeSession: (sessionId: string) => void | Promise<void>;
  onLogout: () => void | Promise<void>;
}

export const SOVEREIGN_REGIONS: AuthRegionOption[] = [
  {
    data_region: 'eu-west-paris',
    title: 'Europe · Paris',
    meta: 'EUR · RGPD',
    locale: 'fr-FR',
    currency: 'EUR',
    complianceLabel: 'RGPD · UE',
  },
  {
    data_region: 'us-east-virginia',
    title: 'Amérique · New York',
    meta: 'USD · CCPA',
    locale: 'en-US',
    currency: 'USD',
    complianceLabel: 'CCPA · US',
  },
  {
    data_region: 'ap-northeast-tokyo',
    title: 'Asie · Tokyo',
    meta: 'JPY · APPI',
    locale: 'ja-JP',
    currency: 'JPY',
    complianceLabel: 'APPI · Japon',
  },
  {
    data_region: 'af-west-dakar',
    title: 'Afrique · Dakar',
    meta: 'XOF · CEDEAO',
    locale: 'fr-SN',
    currency: 'XOF',
    complianceLabel: 'CEDEAO · Sénégal',
  },
];

function getInitials(name: string): string {
  const parts = name
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (parts.length === 0) return 'LC';
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
}

function formatRegionShort(regionCode: string): string {
  const found = SOVEREIGN_REGIONS.find((r) => r.data_region === regionCode);
  return found ? found.title : regionCode;
}

function formatRelativeDate(iso?: string | null): string {
  if (!iso) return 'Actif récemment';
  const parsed = Date.parse(iso);
  if (Number.isNaN(parsed)) return 'Actif récemment';
  const diffMin = Math.max(0, Math.round((Date.now() - parsed) / 60_000));
  if (diffMin < 2) return 'À l’instant';
  if (diffMin < 60) return `Il y a ${diffMin} min`;
  const diffHours = Math.round(diffMin / 60);
  if (diffHours < 24) return `Il y a ${diffHours} h`;
  const diffDays = Math.round(diffHours / 24);
  return `Il y a ${diffDays} j`;
}

function formatAuthMethod(method: string): string {
  const m = method.toLowerCase();
  if (m.includes('passkey') || m.includes('webauthn')) return 'Passkey';
  if (m.includes('password')) return 'Mot de passe';
  return method || 'Vérifié';
}

function renderDeviceIcon(label: string): React.ReactNode {
  const lower = label.toLowerCase();
  if (lower.includes('mac') || lower.includes('desktop') || lower.includes('web')) {
    return <Laptop size={16} />;
  }
  return <Smartphone size={16} />;
}

export const AuthAccountSheet: React.FC<AuthAccountSheetProps> = ({
  open,
  onClose,
  user,
  passkeys,
  sessions,
  currentSessionId = null,
  onLogin,
  onRegister,
  onPasskeyLogin,
  onRegisterPasskey,
  onUpdateRegion,
  onRevokeSession,
  onLogout,
}) => {
  const [authTab, setAuthTab] = useState<'login' | 'register'>('login');
  const [switchingAccount, setSwitchingAccount] = useState(false);

  // Login / Register fields
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [displayName, setDisplayName] = useState('');
  const [signupRegion, setSignupRegion] = useState<AuthRegionOption>(SOVEREIGN_REGIONS[0]);
  const [showPassword, setShowPassword] = useState(false);

  // Add Passkey inline control
  const [addingPasskey, setAddingPasskey] = useState(false);
  const [newPasskeyName, setNewPasskeyName] = useState('iPad Pro • Face ID');

  // Async action states
  const [busyAuth, setBusyAuth] = useState(false);
  const [busyPasskey, setBusyPasskey] = useState(false);
  const [busyRegion, setBusyRegion] = useState<string | null>(null);
  const [revokingId, setRevokingId] = useState<string | null>(null);
  const [busyLogout, setBusyLogout] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setErrorMsg(null);
    setStatusMsg(null);
    setAddingPasskey(false);
    if (!user) {
      setSwitchingAccount(false);
    }
  }, [open, user]);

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

  const activePasskeys = useMemo(
    () => passkeys.filter((pk) => !pk.revoked_at),
    [passkeys]
  );

  const activeSessions = useMemo(
    () => sessions.filter((s) => s.is_active && !s.revoked_at),
    [sessions]
  );

  if (!open) return null;

  const isSignedInView = Boolean(user) && !switchingAccount;

  const handleRegionChange = async (option: AuthRegionOption) => {
    if (!user || busyRegion === option.data_region) return;
    tactileFeedback.playTap('medium');
    setBusyRegion(option.data_region);
    setErrorMsg(null);
    setStatusMsg(null);
    try {
      await onUpdateRegion({
        data_region: option.data_region,
        locale: option.locale,
        currency: option.currency,
      });
      tactileFeedback.playSuccessPop();
      setStatusMsg(`Données migrées vers ${option.title} (${option.meta}).`);
    } catch (err) {
      setErrorMsg(
        err instanceof Error ? err.message : 'Impossible de mettre à jour la région.'
      );
    } finally {
      setBusyRegion(null);
    }
  };

  const handleAddPasskey = async (e: React.FormEvent) => {
    e.preventDefault();
    const label = newPasskeyName.trim();
    if (!label || busyPasskey) return;
    tactileFeedback.playTap('medium');
    setBusyPasskey(true);
    setErrorMsg(null);
    setStatusMsg(null);
    try {
      await onRegisterPasskey(label);
      tactileFeedback.playSettledChime();
      setAddingPasskey(false);
      setNewPasskeyName('Navigateur actuel • Biométrie');
      setStatusMsg(`Passkey « ${label} » enregistrée.`);
    } catch (err) {
      setErrorMsg(
        err instanceof Error ? err.message : "Échec de l'ajout de la Passkey."
      );
    } finally {
      setBusyPasskey(false);
    }
  };

  const handleRevoke = async (sessionId: string) => {
    if (revokingId === sessionId) return;
    tactileFeedback.playFreezeThud();
    setRevokingId(sessionId);
    setErrorMsg(null);
    try {
      await onRevokeSession(sessionId);
      setStatusMsg('Session révoquée immédiatement.');
    } catch (err) {
      setErrorMsg(
        err instanceof Error ? err.message : 'Impossible de révoquer cette session.'
      );
    } finally {
      setRevokingId(null);
    }
  };

  const handleLogout = async () => {
    if (busyLogout) return;
    tactileFeedback.playTap('medium');
    setBusyLogout(true);
    setErrorMsg(null);
    try {
      await onLogout();
      setSwitchingAccount(false);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : 'Déconnexion impossible.');
    } finally {
      setBusyLogout(false);
    }
  };

  const handlePasskeySignIn = async () => {
    if (busyAuth) return;
    tactileFeedback.playTap('medium');
    setBusyAuth(true);
    setErrorMsg(null);
    try {
      await onPasskeyLogin(email.trim() || 'alex@qelya.app');
      tactileFeedback.playSettledChime();
      setSwitchingAccount(false);
    } catch (err) {
      setErrorMsg(
        err instanceof Error
          ? err.message
          : 'Vérification biométrique interrompue.'
      );
    } finally {
      setBusyAuth(false);
    }
  };

  const handleEmailAuthSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (busyAuth) return;
    setErrorMsg(null);

    const cleanEmail = email.trim();
    if (!cleanEmail || !cleanEmail.includes('@')) {
      setErrorMsg('Saisissez une adresse e-mail valide.');
      return;
    }
    if (password.length < 8) {
      setErrorMsg('Le mot de passe doit contenir au moins 8 caractères.');
      return;
    }

    tactileFeedback.playTap('medium');
    setBusyAuth(true);
    try {
      if (authTab === 'login') {
        await onLogin({
          email: cleanEmail,
          password,
          device_label: 'Qelya Web • Navigateur actuel',
        });
      } else {
        const cleanName = displayName.trim();
        if (!cleanName) {
          setErrorMsg('Indiquez votre prénom et nom.');
          setBusyAuth(false);
          return;
        }
        await onRegister({
          email: cleanEmail,
          password,
          display_name: cleanName,
          data_region: signupRegion.data_region,
          locale: signupRegion.locale,
          currency: signupRegion.currency,
        });
      }
      tactileFeedback.playSettledChime();
      setPassword('');
      setSwitchingAccount(false);
    } catch (err) {
      setErrorMsg(
        err instanceof Error
          ? err.message
          : authTab === 'login'
            ? 'Identifiants incorrects. Vérifiez votre e-mail et mot de passe.'
            : 'Impossible de créer ce compte pour le moment.'
      );
    } finally {
      setBusyAuth(false);
    }
  };

  const portalTarget =
    (typeof document !== 'undefined' &&
      (document.getElementById('liquid-os-chassis') ?? document.body)) ||
    null;

  const sheetNode = (
    <div
      className="sheet-backdrop"
      id="auth-account-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Compte, Passkeys et International"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="liquid-sheet hub-sheet" id="auth-account-sheet">
        <div className="sheet-drag-handle" aria-hidden="true" />

        <div className="sheet-header">
          <div className="hub-sheet__header-meta">
            <div className="hub-sheet__title-row">
              <div className="sheet-title">
                {isSignedInView ? 'Compte & Sécurité' : 'Connexion & Compte'}
              </div>
              {isSignedInView && user && (
                <span className="badge badge--finance">
                  <ShieldCheck size={11} />
                  <span>Protégé</span>
                </span>
              )}
            </div>
            <div className="sheet-subtitle">
              {isSignedInView
                ? 'Passkeys, résidence souveraine des données et appareils.'
                : 'Accès instantané par Passkey ou création de compte chiffré.'}
            </div>
          </div>

          <button
            type="button"
            id="btn-close-auth-account"
            className="sheet-close-btn"
            onClick={() => {
              tactileFeedback.playTap('light');
              onClose();
            }}
            aria-label="Fermer Compte et Sécurité"
          >
            <X size={16} />
          </button>
        </div>

        <div className="sheet-body">
          {errorMsg && (
            <div className="hub-inline-banner hub-inline-banner--error" role="alert">
              <AlertCircle size={15} style={{ flexShrink: 0, marginTop: 1 }} />
              <span>{errorMsg}</span>
            </div>
          )}

          {statusMsg && (
            <div className="hub-inline-banner hub-inline-banner--success" role="status">
              <Check size={15} style={{ flexShrink: 0, marginTop: 1 }} />
              <span>{statusMsg}</span>
            </div>
          )}

          {isSignedInView && user ? (
            <>
              {/* Identity Card */}
              <div className="auth-hub__identity">
                <div className="auth-hub__avatar" aria-hidden="true">
                  {getInitials(user.display_name)}
                </div>
                <div className="auth-hub__identity-info">
                  <div className="auth-hub__name-row">
                    <span className="auth-hub__name">{user.display_name}</span>
                    <span className="badge badge--action">
                      {user.tier === 'sovereign' ? 'Souverain' : 'Qelya Pro'}
                    </span>
                  </div>
                  <div className="auth-hub__email">{user.email}</div>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 6, marginTop: 2 }}>
                    <span className="badge badge--neutral">
                      <Globe size={10} />
                      <span>{user.currency} · {user.locale}</span>
                    </span>
                    <span className="badge badge--finance">
                      {user.compliance_framework}
                    </span>
                  </div>
                </div>
              </div>

              {/* Sovereign Data Region & Language Selector */}
              <section className="hub-section" aria-label="Région de données et langue">
                <div className="hub-section__head">
                  <span className="hub-section__title">Région de données &amp; Langue</span>
                  <span className="hub-section__count">Hébergement local</span>
                </div>

                <div className="auth-hub__regions" role="radiogroup" aria-label="Région de données">
                  {SOVEREIGN_REGIONS.map((region) => {
                    const active = user.data_region === region.data_region;
                    const loading = busyRegion === region.data_region;
                    return (
                      <button
                        key={region.data_region}
                        type="button"
                        role="radio"
                        aria-checked={active}
                        className={`auth-hub__region-btn${active ? ' is-active' : ''}`}
                        disabled={Boolean(busyRegion)}
                        onClick={() => void handleRegionChange(region)}
                      >
                        <div className="auth-hub__region-head">
                          <span className="auth-hub__region-title">{region.title}</span>
                          {loading ? (
                            <Loader2 size={13} className="hub-spin" />
                          ) : active ? (
                            <Check size={13} color="#60A5FA" />
                          ) : null}
                        </div>
                        <span className="auth-hub__region-meta">{region.meta}</span>
                      </button>
                    );
                  })}
                </div>
              </section>

              {/* Passkeys / Biometrics */}
              <section className="hub-section" aria-label="Clés d'accès Passkeys">
                <div className="hub-section__head">
                  <span className="hub-section__title">
                    Clés d&apos;accès (Passkeys / Biométrie)
                  </span>
                  <span className="hub-section__count">
                    {activePasskeys.length} active{activePasskeys.length > 1 ? 's' : ''}
                  </span>
                </div>

                <div className="auth-hub__list" role="list">
                  {activePasskeys.length === 0 ? (
                    <div className="hub-empty-box">
                      Aucune Passkey enregistrée. Ajoutez Face ID ou Touch ID pour vous
                      connecter en un geste.
                    </div>
                  ) : (
                    activePasskeys.map((pk) => (
                      <div key={pk.credential_id} role="listitem" className="auth-hub__row">
                        <div className="auth-hub__row-left">
                          <div className="auth-hub__row-icon auth-hub__row-icon--emerald">
                            <KeyRound size={15} />
                          </div>
                          <div className="auth-hub__row-text">
                            <div className="auth-hub__row-title">{pk.device_name}</div>
                            <div className="auth-hub__row-sub tabular-nums">
                              {pk.sign_count} vérifications ·{' '}
                              {formatRelativeDate(pk.last_used_at ?? pk.created_at)}
                            </div>
                          </div>
                        </div>
                        <span className="badge badge--finance">Active</span>
                      </div>
                    ))
                  )}
                </div>

                {addingPasskey ? (
                  <form
                    className="auth-hub__add-passkey-row"
                    onSubmit={(e) => void handleAddPasskey(e)}
                  >
                    <input
                      type="text"
                      id="input-passkey-device"
                      className="sheet-input"
                      value={newPasskeyName}
                      onChange={(e) => setNewPasskeyName(e.target.value)}
                      placeholder="Nom de l'appareil (ex. iPad Pro • Face ID)"
                      aria-label="Nom de la nouvelle Passkey"
                    />
                    <button
                      type="submit"
                      id="btn-confirm-add-passkey"
                      className="auth-hub__add-passkey-btn"
                      disabled={busyPasskey || !newPasskeyName.trim()}
                    >
                      {busyPasskey ? <Loader2 size={14} className="hub-spin" /> : 'Ajouter'}
                    </button>
                  </form>
                ) : (
                  <button
                    type="button"
                    id="btn-add-passkey"
                    className="sheet-secondary-btn"
                    onClick={() => {
                      tactileFeedback.playTap('light');
                      setAddingPasskey(true);
                    }}
                  >
                    <Plus size={14} aria-hidden="true" />
                    <span>Ajouter une Passkey</span>
                  </button>
                )}
              </section>

              {/* Active Devices & Sessions */}
              <section className="hub-section" aria-label="Appareils et sessions actives">
                <div className="hub-section__head">
                  <span className="hub-section__title">Appareils &amp; Sessions actives</span>
                  <span className="hub-section__count">
                    {activeSessions.length} connecté{activeSessions.length > 1 ? 's' : ''}
                  </span>
                </div>

                <div className="auth-hub__list" role="list">
                  {activeSessions.map((session) => {
                    const isCurrent =
                      Boolean(currentSessionId) && session.session_id === currentSessionId;
                    const isRevoking = revokingId === session.session_id;
                    return (
                      <div key={session.session_id} role="listitem" className="auth-hub__row">
                        <div className="auth-hub__row-left">
                          <div className="auth-hub__row-icon">
                            {renderDeviceIcon(session.device_label)}
                          </div>
                          <div className="auth-hub__row-text">
                            <div className="auth-hub__row-title">
                              <span>{session.device_label}</span>
                              {isCurrent && (
                                <span className="badge badge--action">Cet appareil</span>
                              )}
                            </div>
                            <div className="auth-hub__row-sub">
                              {formatRegionShort(session.data_region)} ·{' '}
                              {formatAuthMethod(session.auth_method)} ·{' '}
                              {formatRelativeDate(session.last_seen_at ?? session.created_at)}
                            </div>
                          </div>
                        </div>

                        <button
                          type="button"
                          className="auth-hub__revoke-btn"
                          disabled={isRevoking}
                          onClick={() => void handleRevoke(session.session_id)}
                        >
                          {isRevoking ? '…' : 'Révoquer'}
                        </button>
                      </div>
                    );
                  })}
                </div>
              </section>
            </>
          ) : (
            <>
              {user && switchingAccount && (
                <button
                  type="button"
                  className="sheet-secondary-btn"
                  style={{ height: 34, justifyContent: 'flex-start', padding: '0 12px' }}
                  onClick={() => {
                    tactileFeedback.playTap('light');
                    setSwitchingAccount(false);
                    setErrorMsg(null);
                  }}
                >
                  <ArrowLeft size={14} />
                  <span>Retour au compte de {user.display_name}</span>
                </button>
              )}

              {/* Segmented Connexion / Créer un compte Tabs */}
              <div className="quickpay-tabs" role="tablist" aria-label="Mode d'authentification">
                <button
                  type="button"
                  role="tab"
                  id="tab-auth-login"
                  aria-selected={authTab === 'login'}
                  className={`quickpay-tab${authTab === 'login' ? ' is-active' : ''}`}
                  onClick={() => {
                    tactileFeedback.playTap('light');
                    setAuthTab('login');
                    setErrorMsg(null);
                  }}
                >
                  Connexion
                </button>
                <button
                  type="button"
                  role="tab"
                  id="tab-auth-register"
                  aria-selected={authTab === 'register'}
                  className={`quickpay-tab${authTab === 'register' ? ' is-active' : ''}`}
                  onClick={() => {
                    tactileFeedback.playTap('light');
                    setAuthTab('register');
                    setErrorMsg(null);
                  }}
                >
                  Créer un compte
                </button>
              </div>

              {/* Apple-style 1-Tap Passkey Button */}
              <button
                type="button"
                id="btn-passkey-login"
                className="auth-hub__passkey-hero"
                disabled={busyAuth}
                onClick={() => void handlePasskeySignIn()}
              >
                {busyAuth ? (
                  <Loader2 size={17} className="hub-spin" />
                ) : (
                  <Fingerprint size={19} />
                )}
                <span>Continuer avec Passkey (Face ID / Touch ID)</span>
              </button>

              <div className="auth-hub__divider" aria-hidden="true">
                <span>ou par adresse e-mail</span>
              </div>

              <form
                onSubmit={(e) => void handleEmailAuthSubmit(e)}
                style={{ display: 'flex', flexDirection: 'column', gap: 12 }}
              >
                {authTab === 'register' && (
                  <div className="sheet-field">
                    <label className="sheet-label" htmlFor="auth-display-name">
                      Prénom et nom
                    </label>
                    <input
                      id="auth-display-name"
                      className="sheet-input"
                      type="text"
                      placeholder="ex. Camille Laurent"
                      value={displayName}
                      onChange={(e) => setDisplayName(e.target.value)}
                      autoComplete="name"
                    />
                  </div>
                )}

                <div className="sheet-field">
                  <label className="sheet-label" htmlFor="auth-email">
                    Adresse e-mail
                  </label>
                  <input
                    id="auth-email"
                    className="sheet-input"
                    type="email"
                    placeholder="alex@qelya.app"
                    value={email}
                    onChange={(e) => setEmail(e.target.value)}
                    autoComplete="email"
                  />
                </div>

                <div className="sheet-field">
                  <label className="sheet-label" htmlFor="auth-password">
                    Mot de passe
                  </label>
                  <div className="auth-hub__password-wrap">
                    <input
                      id="auth-password"
                      className="sheet-input"
                      type={showPassword ? 'text' : 'password'}
                      placeholder={
                        authTab === 'login' ? 'Votre mot de passe' : '8 caractères minimum'
                      }
                      value={password}
                      onChange={(e) => setPassword(e.target.value)}
                      autoComplete={
                        authTab === 'login' ? 'current-password' : 'new-password'
                      }
                    />
                    <button
                      type="button"
                      className="auth-hub__password-eye"
                      onClick={() => setShowPassword((v) => !v)}
                      aria-label={
                        showPassword
                          ? 'Masquer le mot de passe'
                          : 'Afficher le mot de passe'
                      }
                    >
                      {showPassword ? <EyeOff size={15} /> : <Eye size={15} />}
                    </button>
                  </div>
                </div>

                {authTab === 'login' && (
                  <div className="auth-hub__demo-hint">
                    <span>
                      Compte test : <strong style={{ color: 'var(--text-primary)' }}>alex@qelya.app</strong> ·{' '}
                      <span className="mono">Liquid2026!</span>
                    </span>
                    <button
                      type="button"
                      id="btn-fill-demo-credentials"
                      className="auth-hub__demo-fill"
                      onClick={() => {
                        tactileFeedback.playTap('light');
                        setEmail('alex@qelya.app');
                        setPassword('Liquid2026!');
                        setErrorMsg(null);
                      }}
                    >
                      Remplir
                    </button>
                  </div>
                )}

                {authTab === 'register' && (
                  <div className="sheet-field">
                    <span className="sheet-label">Région de résidence des données</span>
                    <div className="auth-hub__regions" role="radiogroup" aria-label="Choisir une région">
                      {SOVEREIGN_REGIONS.map((region) => {
                        const active = signupRegion.data_region === region.data_region;
                        return (
                          <button
                            key={region.data_region}
                            type="button"
                            role="radio"
                            aria-checked={active}
                            className={`auth-hub__region-btn${active ? ' is-active' : ''}`}
                            onClick={() => {
                              tactileFeedback.playTap('light');
                              setSignupRegion(region);
                            }}
                          >
                            <div className="auth-hub__region-head">
                              <span className="auth-hub__region-title">{region.title}</span>
                              {active && <Check size={13} color="#60A5FA" />}
                            </div>
                            <span className="auth-hub__region-meta">{region.meta}</span>
                          </button>
                        );
                      })}
                    </div>
                  </div>
                )}

                <button
                  type="submit"
                  id="btn-submit-email-auth"
                  className="sheet-primary-btn"
                  disabled={busyAuth}
                  style={{ marginTop: 4 }}
                >
                  {busyAuth ? (
                    <Loader2 size={16} className="hub-spin" />
                  ) : authTab === 'register' ? (
                    <UserPlus size={16} />
                  ) : (
                    <ShieldCheck size={16} />
                  )}
                  <span>
                    {busyAuth
                      ? 'Vérification…'
                      : authTab === 'login'
                        ? 'Se connecter'
                        : 'Créer mon compte'}
                  </span>
                </button>
              </form>
            </>
          )}
        </div>

        {isSignedInView && user && (
          <div className="sheet-footer">
            <div className="auth-hub__footer-row">
              <button
                type="button"
                id="btn-switch-account"
                className="sheet-secondary-btn"
                onClick={() => {
                  tactileFeedback.playTap('light');
                  setSwitchingAccount(true);
                  setAuthTab('login');
                  setErrorMsg(null);
                  setStatusMsg(null);
                }}
              >
                <UserPlus size={14} />
                <span>Autre compte</span>
              </button>

              <button
                type="button"
                id="btn-logout-account"
                className="auth-hub__logout-btn"
                disabled={busyLogout}
                onClick={() => void handleLogout()}
              >
                {busyLogout ? (
                  <Loader2 size={14} className="hub-spin" />
                ) : (
                  <LogOut size={14} />
                )}
                <span>Se déconnecter</span>
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );

  return portalTarget ? createPortal(sheetNode, portalTarget) : sheetNode;
};

export default AuthAccountSheet;
