import React, { useState } from 'react';
import { Activity, BookOpen, Cpu, Radio, RefreshCw, ShieldCheck, X } from 'lucide-react';
import { formatMinorCurrency, truncateHex } from '../../lib/format';
import { formatHexSpaced } from '../../lib/lcbp';
import type { LedgerJournalResponse, TelemetryFrameLog } from '../../lib/types';

interface TelemetryDrawerProps {
  open: boolean;
  onClose: () => void;
  gatewayLive: boolean;
  wsConnected: boolean;
  devicePubkeyHex: string;
  frames: TelemetryFrameLog[];
  ledger: LedgerJournalResponse | null;
  onRefreshLedger: () => Promise<void>;
}

type DrawerTab = 'wire' | 'sandbox' | 'ledger';

export const TelemetryDrawer: React.FC<TelemetryDrawerProps> = ({
  open,
  onClose,
  gatewayLive,
  wsConnected,
  devicePubkeyHex,
  frames,
  ledger,
  onRefreshLedger,
}) => {
  const [tab, setTab] = useState<DrawerTab>('wire');
  const [refreshingLedger, setRefreshingLedger] = useState(false);

  const latest = frames[0] ?? null;
  const latestWithWasm = frames.find((f) => f.wasmTelemetry) ?? null;
  const latestSigned = frames.find((f) => f.signatureHex) ?? null;

  const compressionRatioPct =
    latest && latest.jsonBytes && latest.jsonBytes > 0
      ? Math.max(0, Math.round((1 - latest.totalBytes / latest.jsonBytes) * 100))
      : null;

  const handleRefreshLedger = async () => {
    setRefreshingLedger(true);
    try {
      await onRefreshLedger();
    } finally {
      setRefreshingLedger(false);
    }
  };

  return (
    <aside
      id="lcbp-telemetry-drawer"
      className={`telemetry-drawer ${open ? 'telemetry-drawer--open' : ''}`}
      aria-label="Inspecteur Ingénierie LCBP"
      aria-hidden={!open}
    >
      <div className="telemetry-header">
        <div className="telemetry-title-group">
          <div className="telemetry-title">
            <Activity size={15} color="#3B82F6" />
            <span>LCBP v0.1 • Inspecteur</span>
          </div>
          <div className="telemetry-subtitle">
            {gatewayLive ? 'Rust liquid-gateway connecté' : 'Fallback Tier 0 Local'} •{' '}
            {wsConnected ? 'WS /ws/lcbp binaire actif' : 'WS en veille'}
          </div>
        </div>

        <button
          type="button"
          id="btn-close-telemetry"
          className="telemetry-close"
          onClick={onClose}
          aria-label="Fermer l'inspecteur LCBP"
        >
          <X size={15} />
        </button>
      </div>

      <div className="telemetry-tabs" role="tablist">
        <button
          type="button"
          id="telemetry-tab-wire"
          role="tab"
          aria-selected={tab === 'wire'}
          className={`telemetry-tab ${tab === 'wire' ? 'telemetry-tab--active' : ''}`}
          onClick={() => setTab('wire')}
        >
          Trames LCBP ({frames.length})
        </button>
        <button
          type="button"
          id="telemetry-tab-sandbox"
          role="tab"
          aria-selected={tab === 'sandbox'}
          className={`telemetry-tab ${tab === 'sandbox' ? 'telemetry-tab--active' : ''}`}
          onClick={() => setTab('sandbox')}
        >
          Wasm &amp; Crypto
        </button>
        <button
          type="button"
          id="telemetry-tab-ledger"
          role="tab"
          aria-selected={tab === 'ledger'}
          className={`telemetry-tab ${tab === 'ledger' ? 'telemetry-tab--active' : ''}`}
          onClick={() => {
            setTab('ledger');
            void handleRefreshLedger();
          }}
        >
          Ledger
        </button>
      </div>

      <div className="telemetry-body">
        {tab === 'wire' && (
          <>
            <div className="telemetry-kpi-grid">
              <div className="telemetry-kpi">
                <span className="telemetry-kpi-label">Latence dernière carte</span>
                <span className="telemetry-kpi-value mono tabular-nums" id="telemetry-latest-latency">
                  {latest?.latencyMs !== undefined ? `${latest.latencyMs} ms` : '—'}
                </span>
              </div>
              <div className="telemetry-kpi">
                <span className="telemetry-kpi-label">Gain binaire vs JSON</span>
                <span className="telemetry-kpi-value mono tabular-nums" style={{ color: 'var(--accent-finance)' }}>
                  {compressionRatioPct !== null ? `−${compressionRatioPct}%` : '—'}
                </span>
              </div>
            </div>

            {latest && latest.jsonBytes && (
              <div className="telemetry-section">
                <div className="telemetry-section-head">
                  <span className="telemetry-section-title">Ratio de compression LCBP v0.1</span>
                  <span className="mono tabular-nums" style={{ fontSize: 11, color: 'var(--accent-finance)' }}>
                    {latest.totalBytes} B / {latest.jsonBytes} B JSON
                  </span>
                </div>
                <div className="compression-bar-track">
                  <div
                    className="compression-bar-fill"
                    style={{
                      width: `${Math.min(100, Math.max(8, Math.round((latest.totalBytes / latest.jsonBytes) * 100)))}%`,
                    }}
                  />
                </div>
              </div>
            )}

            {frames.length === 0 ? (
              <div className="telemetry-section" style={{ color: 'var(--text-secondary)', fontSize: 12 }}>
                Déclenchez une intention (ex. <code className="mono">split 48 3</code>) ou un scan L’Œil pour
                capturer les trames binaires LCBP v0.1 chiffrées ChaCha20-Poly1305.
              </div>
            ) : (
              frames.slice(0, 8).map((frm) => (
                <div key={frm.id} className="telemetry-section">
                  <div className="telemetry-section-head">
                    <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                      <span className="badge badge--action mono">{frm.opCode}</span>
                      <span className="badge badge--finance">
                        <ShieldCheck size={11} />
                        {frm.verifiedWire ? 'AEAD OK' : 'Raw'}
                      </span>
                    </div>
                    <span className="mono tabular-nums" style={{ fontSize: 10.5, color: 'var(--text-muted)' }}>
                      {frm.timestamp} • {frm.totalBytes} B
                    </span>
                  </div>

                  <div className="telemetry-meta-list">
                    <div className="telemetry-meta-item">
                      <span className="telemetry-meta-key">Magic / Ver</span>
                      <span className="telemetry-meta-val mono">
                        {frm.magicHex} {frm.versionHex} ({frm.source})
                      </span>
                    </div>
                    <div className="telemetry-meta-item">
                      <span className="telemetry-meta-key">CardID (u64 BE)</span>
                      <span className="telemetry-meta-val mono tabular-nums">{frm.cardId}</span>
                    </div>
                    <div className="telemetry-meta-item">
                      <span className="telemetry-meta-key">Payload (LEB128)</span>
                      <span className="telemetry-meta-val mono tabular-nums">{frm.payloadLen} octets</span>
                    </div>
                    <div className="telemetry-meta-item">
                      <span className="telemetry-meta-key">AuthTag (16B)</span>
                      <span className="telemetry-meta-val mono" style={{ color: 'var(--accent-finance)' }}>
                        {truncateHex(frm.authTagHex, 8, 8)}
                      </span>
                    </div>
                  </div>

                  <div className="hex-dump">
                    <span className="hex-magic">{formatHexSpaced(frm.rawHex.slice(0, 6))}</span>{' '}
                    <span>{formatHexSpaced(frm.rawHex.slice(6, Math.max(6, frm.rawHex.length - 32)), 42)}</span>{' '}
                    <span className="hex-tag">{formatHexSpaced(frm.rawHex.slice(-32))}</span>
                  </div>
                </div>
              ))
            )}
          </>
        )}

        {tab === 'sandbox' && (
          <>
            <div className="telemetry-section">
              <div className="telemetry-section-head">
                <span className="telemetry-section-title" style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  <Cpu size={14} color="#3B82F6" />
                  Wasmtime LSM Sandbox
                </span>
                <span className="badge badge--action">
                  {latestWithWasm?.wasmTelemetry?.service_id ?? 'En attente'}
                </span>
              </div>

              {latestWithWasm?.wasmTelemetry ? (
                <>
                  <div className="telemetry-meta-list">
                    <div className="telemetry-meta-item">
                      <span className="telemetry-meta-key">Fuel consommé</span>
                      <span className="telemetry-meta-val mono tabular-nums">
                        {latestWithWasm.wasmTelemetry.fuel_consumed.toLocaleString('fr-FR')} /{' '}
                        {latestWithWasm.wasmTelemetry.fuel_budget.toLocaleString('fr-FR')}
                      </span>
                    </div>
                    <div className="telemetry-meta-item">
                      <span className="telemetry-meta-key">Durée exécution</span>
                      <span className="telemetry-meta-val mono tabular-nums">
                        {latestWithWasm.wasmTelemetry.duration_us.toLocaleString('fr-FR')} µs
                      </span>
                    </div>
                  </div>
                  <div className="compression-bar-track">
                    <div
                      className="compression-bar-fill"
                      style={{
                        width: `${Math.min(
                          100,
                          Math.max(
                            4,
                            Math.round(
                              (latestWithWasm.wasmTelemetry.fuel_consumed /
                                Math.max(1, latestWithWasm.wasmTelemetry.fuel_budget)) *
                                100
                            )
                          )
                        )}%`,
                      }}
                    />
                  </div>
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 5 }}>
                    <span className="telemetry-meta-key">Contrôles Egress (Zero-Trust)</span>
                    {latestWithWasm.wasmTelemetry.egress_checks.map((chk, idx) => (
                      <div
                        key={idx}
                        className="mono"
                        style={{
                          fontSize: 10.5,
                          padding: '5px 8px',
                          borderRadius: 7,
                          background: 'var(--bg-surface-inset)',
                          color: chk.startsWith('DENY') ? 'var(--accent-alert)' : 'var(--accent-finance)',
                        }}
                      >
                        {chk}
                      </div>
                    ))}
                  </div>
                </>
              ) : (
                <div style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                  Lancez une requête Tier 1/2 (ex. <code className="mono">resto 15e 5min</code> ou{' '}
                  <code className="mono">comparer casque 349</code>) pour inspecter la consommation de fuel Wasmtime.
                </div>
              )}
            </div>

            <div className="telemetry-section">
              <div className="telemetry-section-head">
                <span className="telemetry-section-title" style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  <ShieldCheck size={14} color="#10B981" />
                  Preuves Ed25519 &amp; Enclave Appareil
                </span>
                <span className="badge badge--finance">Actif</span>
              </div>
              <div className="telemetry-meta-item">
                <span className="telemetry-meta-key">Clé Publique Enclave</span>
                <span className="telemetry-meta-val mono">{truncateHex(devicePubkeyHex, 20, 10)}</span>
              </div>
              <div className="telemetry-meta-item">
                <span className="telemetry-meta-key">Dernière signature paiement</span>
                <span className="telemetry-meta-val mono" style={{ color: 'var(--accent-finance)' }}>
                  {latestSigned?.signatureHex
                    ? truncateHex(latestSigned.signatureHex, 20, 10)
                    : 'Effectuez un maintien 800 ms pour signer'}
                </span>
              </div>
            </div>

            <div className="telemetry-section">
              <div className="telemetry-section-head">
                <span className="telemetry-section-title" style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  <Radio size={14} color="#3B82F6" />
                  Flux binaire WebSocket (/ws/lcbp)
                </span>
                <span className={`badge ${wsConnected ? 'badge--finance' : 'badge--neutral'}`}>
                  {wsConnected ? 'Connecté' : 'Standby'}
                </span>
              </div>
              <div style={{ fontSize: 11.5, color: 'var(--text-secondary)', lineHeight: 1.45 }}>
                Chaque frame reçue en <code className="mono">ArrayBuffer</code> est parsée directement en TypeScript
                (Magic <code className="mono">0x4C</code>, Version <code className="mono">0x01</code>, CardID u64 BE,
                varint LEB128, AuthTag 16 octets).
              </div>
            </div>
          </>
        )}

        {tab === 'ledger' && (
          <>
            <div className="telemetry-section">
              <div className="telemetry-section-head">
                <span className="telemetry-section-title" style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  <BookOpen size={14} color="#10B981" />
                  Balance Double-Entrée
                </span>
                <button
                  type="button"
                  id="btn-refresh-ledger"
                  className="micro-btn"
                  disabled={refreshingLedger}
                  onClick={() => void handleRefreshLedger()}
                >
                  <RefreshCw size={11} />
                  Actualiser
                </button>
              </div>

              {ledger ? (
                <>
                  <div className="telemetry-kpi-grid">
                    <div className="telemetry-kpi">
                      <span className="telemetry-kpi-label">Total Débits</span>
                      <span className="telemetry-kpi-value mono tabular-nums" style={{ fontSize: 14 }}>
                        {formatMinorCurrency(ledger.trial_balance.global_debits_minor)}
                      </span>
                    </div>
                    <div className="telemetry-kpi">
                      <span className="telemetry-kpi-label">Total Crédits</span>
                      <span className="telemetry-kpi-value mono tabular-nums" style={{ fontSize: 14 }}>
                        {formatMinorCurrency(ledger.trial_balance.global_credits_minor)}
                      </span>
                    </div>
                  </div>
                  <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', fontSize: 11.5 }}>
                    <span style={{ color: 'var(--text-secondary)' }}>
                      {ledger.trial_balance.total_entries} écritures • {ledger.trial_balance.total_lines} lignes
                    </span>
                    <span
                      className={`badge tabular-nums ${
                        ledger.trial_balance.is_balanced ? 'badge--finance' : 'badge--alert'
                      }`}
                      id="ledger-balance-status"
                    >
                      Drift : {formatMinorCurrency(ledger.trial_balance.global_drift_minor)}
                    </span>
                  </div>
                </>
              ) : (
                <div style={{ fontSize: 12, color: 'var(--text-secondary)' }}>Chargement du journal…</div>
              )}
            </div>

            {ledger?.entries.slice(0, 10).map((entry) => (
              <div key={entry.id} className="ledger-entry-card">
                <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
                  <span style={{ fontSize: 12, fontWeight: 600, color: 'var(--text-primary)' }}>
                    {entry.description}
                  </span>
                  <span className="badge badge--neutral mono">{entry.entry_type}</span>
                </div>
                {entry.lines.map((line) => (
                  <div key={line.id} className="ledger-line-row mono">
                    <span style={{ color: 'var(--text-secondary)', overflow: 'hidden', textOverflow: 'ellipsis' }}>
                      {line.account}
                    </span>
                    <span className={line.direction === 'DEBIT' ? 'ledger-dir-debit' : 'ledger-dir-credit'}>
                      {line.direction} {formatMinorCurrency(line.amount_minor, line.currency)}
                    </span>
                  </div>
                ))}
              </div>
            ))}
          </>
        )}
      </div>
    </aside>
  );
};
