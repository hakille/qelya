import React, { useEffect, useMemo, useState } from 'react';
import { createPortal } from 'react-dom';
import {
  AlertCircle,
  Check,
  ChevronDown,
  ChevronRight,
  ChevronUp,
  Loader2,
  Plus,
  X,
} from 'lucide-react';
import { tactileFeedback } from '../../lib/haptics';

export type McpToolAccessMode = 'read' | 'write';

/**
 * Matches Rust `liquid_mcp::McpToolSpec`.
 */
export interface McpToolSpecDto {
  name: string;
  description: string;
  access: McpToolAccessMode;
  required_scope: string;
  input_schema?: Record<string, unknown>;
}

/**
 * Matches Rust `liquid_mcp::McpResourceSpec`.
 */
export interface McpResourceSpecDto {
  uri: string;
  name: string;
  description: string;
  mime_type: string;
}

/**
 * Matches Rust `liquid_mcp::McpServerInfo`.
 */
export interface McpServerDto {
  server_id: string;
  name: string;
  category: string;
  description: string;
  endpoint_url: string;
  connected: boolean;
  builtin: boolean;
  scopes: string[];
  tools: McpToolSpecDto[];
  resources?: McpResourceSpecDto[];
  last_call_epoch_ms?: number | null;
  call_count: number;
}

export interface RegisterMcpServerPayload {
  name: string;
  endpoint_url: string;
  category: string;
}

export interface ConnectedAppsSheetProps {
  open: boolean;
  onClose: () => void;
  servers: McpServerDto[];
  busyServerId?: string | null;
  onToggleServer: (serverId: string, connected: boolean) => void | Promise<void>;
  onQuickRunServer: (server: McpServerDto) => void | Promise<void>;
  onRegisterServer: (payload: RegisterMcpServerPayload) => void | Promise<void>;
}

const CATEGORY_PRESETS = [
  'Productivité',
  'Voyage',
  'Météo',
  'Finances',
  'Recherche',
  'Musique',
  'Maison',
] as const;

/**
 * Bespoke minimal vector brand marks styled in the strict OLED + 3-accent palette.
 */
function renderBrandBadge(server: McpServerDto): {
  toneClass: string;
  svg: React.ReactNode;
} {
  const id = server.server_id.toLowerCase();
  const name = server.name.toLowerCase();

  // Google Calendar & Gmail
  if (id.includes('google') || name.includes('google') || name.includes('gmail')) {
    return {
      toneClass: 'apps-hub__brand-badge--blue',
      svg: (
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <rect x="3" y="4.5" width="18" height="15" rx="3.5" stroke="currentColor" strokeWidth="1.8" />
          <path d="M4.5 7.5L12 13L19.5 7.5" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
          <circle cx="17.5" cy="16.5" r="2" fill="#10B981" />
        </svg>
      ),
    };
  }

  // Météo Mondiale
  if (id.includes('weather') || name.includes('météo') || name.includes('meteo')) {
    return {
      toneClass: 'apps-hub__brand-badge--amber',
      svg: (
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <circle cx="9.5" cy="9.5" r="3.5" stroke="#FBBF24" strokeWidth="1.8" />
          <path d="M9.5 3.5V4.8M9.5 14.2V15.5M3.5 9.5H4.8M14.2 9.5H15.5M5.3 5.3L6.2 6.2" stroke="#FBBF24" strokeWidth="1.6" strokeLinecap="round" />
          <path d="M9.5 19H17.2C19.3 19 20.8 17.6 20.8 15.7C20.8 14 19.5 12.6 17.8 12.5C17.3 10.6 15.6 9.3 13.6 9.3C11.4 9.3 9.7 10.9 9.4 13C7.9 13.2 6.8 14.4 6.8 16C6.8 17.7 8 19 9.5 19Z" fill="#0A0F1D" stroke="#60A5FA" strokeWidth="1.7" strokeLinejoin="round" />
        </svg>
      ),
    };
  }

  // Encyclopédie & Savoir
  if (id.includes('wiki') || id.includes('knowledge') || name.includes('encyclop')) {
    return {
      toneClass: 'apps-hub__brand-badge--slate',
      svg: (
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <path d="M4 6.5C4 5.4 4.9 4.5 6 4.5H10.5C11.3 4.5 12 5.2 12 6V19.5C12 18.7 11.3 18 10.5 18H5.5C4.7 18 4 17.3 4 16.5V6.5Z" stroke="currentColor" strokeWidth="1.7" strokeLinejoin="round" />
          <path d="M20 6.5C20 5.4 19.1 4.5 18 4.5H13.5C12.7 4.5 12 5.2 12 6V19.5C12 18.7 12.7 18 13.5 18H18.5C19.3 18 20 17.3 20 16.5V6.5Z" stroke="currentColor" strokeWidth="1.7" strokeLinejoin="round" />
        </svg>
      ),
    };
  }

  // Vols & Voyages
  if (id.includes('flight') || id.includes('travel') || name.includes('vol')) {
    return {
      toneClass: 'apps-hub__brand-badge--blue',
      svg: (
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <path d="M20.5 4.5L14.2 10.8L17.5 19.2L15.4 20.5L10.8 13.6L6.6 17.3L7.2 20L5.6 21L4 17.6L0.8 16L1.8 14.4L4.5 15L8.2 10.8L1.5 6.2L2.8 4.1L11.2 7.4L17.5 1.5C18.4 0.7 19.8 0.8 20.6 1.6C21.4 2.4 21.3 3.7 20.5 4.5Z" transform="translate(1 1) scale(0.92)" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      ),
    };
  }

  // GitHub
  if (id.includes('github') || name.includes('github')) {
    return {
      toneClass: 'apps-hub__brand-badge--slate',
      svg: (
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <circle cx="7" cy="6.5" r="2.2" stroke="currentColor" strokeWidth="1.8" />
          <circle cx="17" cy="7.5" r="2.2" stroke="currentColor" strokeWidth="1.8" />
          <circle cx="7" cy="17.5" r="2.2" stroke="currentColor" strokeWidth="1.8" />
          <path d="M7 8.7V15.3M17 9.7C17 13 14.5 14 10.5 14H7" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
        </svg>
      ),
    };
  }

  // Spotify
  if (id.includes('spotify') || name.includes('spotify')) {
    return {
      toneClass: 'apps-hub__brand-badge--emerald',
      svg: (
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <circle cx="12" cy="12" r="9" stroke="currentColor" strokeWidth="1.7" />
          <path d="M7.6 9.6C10.5 8.7 13.9 8.9 16.5 10.2" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
          <path d="M8.4 12.7C10.8 12 13.4 12.2 15.5 13.3" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" />
          <path d="M9.3 15.6C11.1 15.1 13 15.3 14.5 16.1" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
        </svg>
      ),
    };
  }

  // External / Custom App
  return {
    toneClass: 'apps-hub__brand-badge--blue',
    svg: (
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" aria-hidden="true">
        <rect x="4" y="4" width="6.5" height="6.5" rx="2" stroke="currentColor" strokeWidth="1.7" />
        <rect x="13.5" y="4" width="6.5" height="6.5" rx="2" stroke="currentColor" strokeWidth="1.7" />
        <rect x="4" y="13.5" width="6.5" height="6.5" rx="2" stroke="currentColor" strokeWidth="1.7" />
        <path d="M16.75 13.5V20M13.5 16.75H20" stroke="#10B981" strokeWidth="1.9" strokeLinecap="round" />
      </svg>
    ),
  };
}

export const ConnectedAppsSheet: React.FC<ConnectedAppsSheetProps> = ({
  open,
  onClose,
  servers,
  busyServerId = null,
  onToggleServer,
  onQuickRunServer,
  onRegisterServer,
}) => {
  const [togglingId, setTogglingId] = useState<string | null>(null);
  const [runningId, setRunningId] = useState<string | null>(null);
  const [addExpanded, setAddExpanded] = useState(false);
  const [customName, setCustomName] = useState('');
  const [customUrl, setCustomUrl] = useState('');
  const [customCategory, setCustomCategory] = useState<string>('Productivité');
  const [registerBusy, setRegisterBusy] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [formSuccess, setFormSuccess] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setFormError(null);
    setFormSuccess(null);
  }, [open]);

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

  const activeCount = useMemo(
    () => servers.filter((s) => s.connected).length,
    [servers]
  );

  if (!open) return null;

  const handleToggle = async (server: McpServerDto) => {
    if (togglingId === server.server_id) return;
    tactileFeedback.playTap('medium');
    setTogglingId(server.server_id);
    try {
      await onToggleServer(server.server_id, !server.connected);
    } finally {
      setTogglingId(null);
    }
  };

  const handleQuickRun = async (server: McpServerDto) => {
    if (!server.connected || runningId === server.server_id || busyServerId === server.server_id) {
      return;
    }
    tactileFeedback.playSuccessPop();
    setRunningId(server.server_id);
    try {
      await onQuickRunServer(server);
    } finally {
      setRunningId(null);
    }
  };

  const handleRegisterSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setFormError(null);
    setFormSuccess(null);

    const name = customName.trim();
    const endpoint_url = customUrl.trim();
    const category = customCategory.trim() || 'Personnalisé';

    if (!name) {
      setFormError('Indiquez le nom du service à connecter.');
      return;
    }
    if (!/^https?:\/\/.+/i.test(endpoint_url)) {
      setFormError("L'adresse doit commencer par https:// ou http://");
      return;
    }

    tactileFeedback.playTap('medium');
    setRegisterBusy(true);
    try {
      await onRegisterServer({ name, endpoint_url, category });
      tactileFeedback.playSettledChime();
      setCustomName('');
      setCustomUrl('');
      setCustomCategory('Productivité');
      setAddExpanded(false);
      setFormSuccess(`${name} est maintenant connecté à votre espace.`);
    } catch (err) {
      setFormError(
        err instanceof Error ? err.message : 'Impossible de connecter ce service.'
      );
    } finally {
      setRegisterBusy(false);
    }
  };

  const portalTarget =
    (typeof document !== 'undefined' &&
      (document.getElementById('liquid-os-chassis') ?? document.body)) ||
    null;

  const sheetNode = (
    <div
      className="sheet-backdrop"
      id="connected-apps-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Apps Connectées"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="liquid-sheet hub-sheet" id="connected-apps-sheet">
        <div className="sheet-drag-handle" aria-hidden="true" />

        <div className="sheet-header">
          <div className="hub-sheet__header-meta">
            <div className="hub-sheet__title-row">
              <div className="sheet-title">Apps Connectées</div>
              <span className="badge badge--finance tabular-nums">
                {activeCount}/{servers.length} actives
              </span>
            </div>
            <div className="sheet-subtitle">
              Vos services remontent leurs données — Qelya génère des cartes sur mesure.
            </div>
          </div>

          <button
            type="button"
            id="btn-close-connected-apps"
            className="sheet-close-btn"
            onClick={() => {
              tactileFeedback.playTap('light');
              onClose();
            }}
            aria-label="Fermer Apps Connectées"
          >
            <X size={16} />
          </button>
        </div>

        <div className="sheet-body">
          {formSuccess && (
            <div className="hub-inline-banner hub-inline-banner--success" role="status">
              <Check size={15} style={{ flexShrink: 0, marginTop: 1 }} />
              <span>{formSuccess}</span>
            </div>
          )}

          <div className="apps-hub__list" role="list">
            {servers.map((server) => {
              const badge = renderBrandBadge(server);
              const isRunning =
                runningId === server.server_id || busyServerId === server.server_id;
              const isToggling = togglingId === server.server_id;
              const toolCount = server.tools?.length ?? 0;
              const toolLabel =
                toolCount <= 1 ? `${toolCount} outil` : `${toolCount} outils`;

              return (
                <article
                  key={server.server_id}
                  role="listitem"
                  className={`apps-hub__card${server.connected ? '' : ' apps-hub__card--off'}`}
                  data-server-id={server.server_id}
                >
                  <div className="apps-hub__card-top">
                    <div className={`apps-hub__brand-badge ${badge.toneClass}`}>
                      {badge.svg}
                    </div>

                    <div className="apps-hub__card-info">
                      <div className="apps-hub__name-row">
                        <span className="apps-hub__name">{server.name}</span>
                        <span className="apps-hub__cat-pill">{server.category}</span>
                        {!server.builtin && (
                          <span className="badge badge--action">Externe</span>
                        )}
                      </div>
                      <p className="apps-hub__card-desc">{server.description}</p>
                    </div>

                    <button
                      type="button"
                      role="switch"
                      aria-checked={server.connected}
                      aria-label={`${server.connected ? 'Désactiver' : 'Activer'} ${server.name}`}
                      className={`liquid-switch${server.connected ? ' is-on' : ''}`}
                      disabled={isToggling}
                      onClick={() => void handleToggle(server)}
                    />
                  </div>

                  <div className="apps-hub__card-foot">
                    <div className="apps-hub__foot-meta">
                      <span className="apps-hub__tool-pill">
                        <span
                          className={`apps-hub__state-dot${server.connected ? '' : ' apps-hub__state-dot--off'}`}
                          aria-hidden="true"
                        />
                        <span>{toolLabel}</span>
                      </span>
                      {server.call_count > 0 && (
                        <span className="apps-hub__tool-pill">
                          {server.call_count} {server.call_count > 1 ? 'cartes' : 'carte'}
                        </span>
                      )}
                    </div>

                    <button
                      type="button"
                      className="apps-hub__preview-btn"
                      disabled={!server.connected || isRunning}
                      onClick={() => void handleQuickRun(server)}
                    >
                      {isRunning ? (
                        <>
                          <Loader2 size={12} className="hub-spin" />
                          <span>Création…</span>
                        </>
                      ) : server.connected ? (
                        <>
                          <span>Tester en carte</span>
                          <ChevronRight size={13} />
                        </>
                      ) : (
                        <span>Désactivée</span>
                      )}
                    </button>
                  </div>
                </article>
              );
            })}
          </div>

          {/* Expandable External MCP App Registration */}
          <div className="apps-hub__add-box">
            <button
              type="button"
              id="btn-toggle-add-mcp"
              className="apps-hub__add-toggle"
              aria-expanded={addExpanded}
              onClick={() => {
                tactileFeedback.playTap('light');
                setAddExpanded((v) => !v);
                setFormError(null);
              }}
            >
              <span className="apps-hub__add-toggle-left">
                <span className="apps-hub__add-icon" aria-hidden="true">
                  <Plus size={14} />
                </span>
                <span>+ Connecter une application externe</span>
              </span>
              {addExpanded ? <ChevronUp size={16} /> : <ChevronDown size={16} />}
            </button>

            {addExpanded && (
              <form className="apps-hub__add-form" onSubmit={(e) => void handleRegisterSubmit(e)}>
                <div className="sheet-field" style={{ paddingTop: 12 }}>
                  <label className="sheet-label" htmlFor="mcp-custom-name">
                    Nom de l’application
                  </label>
                  <input
                    id="mcp-custom-name"
                    className="sheet-input"
                    type="text"
                    placeholder="ex. Notion, SNCF Connect, Linear…"
                    value={customName}
                    onChange={(e) => setCustomName(e.target.value)}
                    autoComplete="off"
                  />
                </div>

                <div className="sheet-field">
                  <label className="sheet-label" htmlFor="mcp-custom-url">
                    URL du service (https://…)
                  </label>
                  <input
                    id="mcp-custom-url"
                    className="sheet-input"
                    type="url"
                    placeholder="https://connect.monservice.app/v1"
                    value={customUrl}
                    onChange={(e) => setCustomUrl(e.target.value)}
                    autoComplete="off"
                  />
                </div>

                <div className="sheet-field">
                  <span className="sheet-label">Catégorie</span>
                  <div className="apps-hub__cat-chips">
                    {CATEGORY_PRESETS.map((cat) => (
                      <button
                        key={cat}
                        type="button"
                        className={`apps-hub__cat-chip${customCategory === cat ? ' is-active' : ''}`}
                        onClick={() => {
                          tactileFeedback.playTap('light');
                          setCustomCategory(cat);
                        }}
                      >
                        {cat}
                      </button>
                    ))}
                  </div>
                </div>

                {formError && (
                  <div className="hub-inline-banner hub-inline-banner--error" role="alert">
                    <AlertCircle size={15} style={{ flexShrink: 0, marginTop: 1 }} />
                    <span>{formError}</span>
                  </div>
                )}

                <button
                  type="submit"
                  id="btn-submit-custom-mcp"
                  className="sheet-primary-btn"
                  disabled={registerBusy}
                >
                  {registerBusy ? (
                    <Loader2 size={15} className="hub-spin" />
                  ) : (
                    <Plus size={15} />
                  )}
                  <span>{registerBusy ? 'Connexion en cours…' : 'Connecter cette app'}</span>
                </button>
              </form>
            )}
          </div>
        </div>
      </div>
    </div>
  );

  return portalTarget ? createPortal(sheetNode, portalTarget) : sheetNode;
};

export default ConnectedAppsSheet;
