import { useEffect, useState } from 'react';
import { Network, Plus, X } from 'lucide-react';
import { changeSettings, errorMessage, requestJson } from './api';
import HelpLink from './HelpLink';
import type { StationDiagnostics } from './diagnostics';
import { t } from './i18n';
import { onPairingEvent, type PairedRole } from './pairing';
import './NetworkSettings.css';
import { useHiddenSettings } from './uiMode';
import { useLoad } from './useLoad';

/** `GET /api/v1/network` (docs/17 §4.8). */
interface NetworkInfo {
  lan_enabled: boolean;
  mdns: boolean;
  mdns_state: { state: string; error?: string } | null;
  urls: string[];
  /** The URLs in rank order, with the interface and the kind (FR-SET-008). */
  addresses?: StationAddress[];
  /** The URL in the QR code: `network.qr_host` when available, else the first URL. */
  qr_url?: string | null;
  /** The stored `network.qr_host`. */
  qr_host?: string | null;
  qr_host_available?: boolean;
  qr_svg: string | null;
  restart_required: boolean;
  /** What must allow LAN access on this system (FR-NET-001); null outside Windows. */
  firewall?: FirewallHint | null;
}

/** `firewall` of `GET /api/v1/network`: the program and the administrator commands. */
interface FirewallHint {
  system: string;
  program: string;
  profile: string;
  commands: string[];
}

/** One entry of `addresses` of `GET /api/v1/network` (docs/17 §4.8). */
interface StationAddress {
  url: string;
  host: string;
  interface: string | null;
  kind: string;
}

interface PairedClient {
  client_id: string;
  client_name: string;
  /** `owner` only for the owner claim of a headless station (docs/17 §2). */
  role: PairedRole | 'owner';
  last_seen_utc: string | null;
  connected: boolean;
}

interface OpenPairing {
  role: PairedRole;
  pin: string;
  qr_payload: string;
  qr_svg: string;
  /** Local deadline from `ttl_s`, so a clock difference has no effect. */
  deadline_ms: number;
}

const POLL_MS = 5000;

const svgSource = (svg: string) => `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;

/** Remaining time as m:ss. */
export function formatLeft(ms: number): string {
  const seconds = Math.max(0, Math.ceil(ms / 1000));
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
}

/** The latency p50 / p95 of the open socket of a client, from `client.perf` (FR-NET-005). */
export function clientLatency(doc: StationDiagnostics | null, clientId: string): string {
  const perf = doc?.stream.hub?.clients.find((client) => client.client_id === clientId && client.perf)?.perf;
  if (typeof perf?.e2e_p50_ms !== 'number' || typeof perf.e2e_p95_ms !== 'number') return '—';
  return t('network.ms', {
    e2e_p50_ms: Math.round(perf.e2e_p50_ms),
    e2e_p95_ms: Math.round(perf.e2e_p95_ms),
  });
}

interface StoredNetwork {
  lan_enabled: boolean;
  mdns: boolean;
}

interface NetworkState {
  info: NetworkInfo;
  stored: StoredNetwork;
}

interface ClientState {
  clients: PairedClient[];
  diagnostics: StationDiagnostics | null;
}

async function readNetwork(path: string, signal: AbortSignal): Promise<NetworkState> {
  const [info, app] = await Promise.all([
    requestJson<NetworkInfo>(path, { signal }),
    requestJson<{ settings: { network: StoredNetwork } }>('/api/v1/settings/app', { signal }),
  ]);
  return { info, stored: app.settings.network };
}

async function readClients(path: string, signal: AbortSignal): Promise<ClientState> {
  const [list, diagnostics] = await Promise.all([
    requestJson<{ clients: PairedClient[] }>(path, { signal }),
    requestJson<StationDiagnostics>('/api/v1/diagnostics', { signal }).catch(() => null),
  ]);
  return { clients: list.clients, diagnostics };
}

/**
 * Settings → Network (FR-SET-008, FR-NET-001, FR-NET-003, FR-NET-004,
 * FR-NET-006, docs/13 §7.4). Only the owner sees this section. It has no
 * HTTPS control, because the station has no HTTPS yet (FR-NET-007, A11).
 */
export default function NetworkSettings() {
  const network = useLoad<NetworkState>('/api/v1/network', { read: readNetwork });
  const paired = useLoad<ClientState>('/api/v1/pairing/clients', { read: readClients, pollMs: POLL_MS });
  const { info = null, stored = null } = network.data ?? {};
  const { clients = [], diagnostics = null } = paired.data ?? {};
  const loadClients = paired.reload;
  const [role, setRole] = useState<PairedRole>('viewer');
  const [pairing, setPairing] = useState<OpenPairing | null>(null);
  const [now, setNow] = useState(() => Date.now());
  const [message, setMessage] = useState('');
  const [error, setError] = useState('');

  const loadError = network.error ?? paired.error;
  const fail = (reason: unknown) => setError(t('network.error', { message: errorMessage(reason) }));

  // A paired client closes the pairing panel (FR-UI-004 events, owner only).
  useEffect(
    () =>
      onPairingEvent((event) => {
        if (event.type === 'pairing.paired') {
          setPairing(null);
          setMessage(
            t('network.paired', { name: String(event.data.client_name), role: String(event.data.role) }),
          );
        }
        if (event.type === 'pairing.ended') {
          setPairing(null);
          setMessage(t('network.ended'));
        }
        void loadClients();
      }),
    [loadClients],
  );

  // The countdown of the open pairing; the panel closes at the end.
  useEffect(() => {
    if (!pairing) return;
    const timer = window.setInterval(() => {
      const current = Date.now();
      setNow(current);
      if (current >= pairing.deadline_ms) {
        setPairing(null);
        setMessage(t('network.expired'));
      }
    }, 250);
    return () => window.clearInterval(timer);
  }, [pairing]);

  /** Shows the new value at once; the reload gives the stored value. */
  async function change(patch: Partial<StoredNetwork & { qr_host: string | null }>, shown: NetworkState) {
    setError('');
    network.replace(shown);
    try {
      await changeSettings('/api/v1/settings/app', {
        method: 'PATCH',
        body: JSON.stringify({ network: patch }),
      });
    } catch (reason) {
      fail(reason);
    }
    await network.reload();
  }

  function toggle(key: keyof StoredNetwork, value: boolean) {
    if (network.data)
      void change({ [key]: value }, { ...network.data, stored: { ...network.data.stored, [key]: value } });
  }

  function selectQrHost(host: string) {
    const qr_host = host || null;
    if (network.data) void change({ qr_host }, { ...network.data, info: { ...network.data.info, qr_host } });
  }

  async function addDevice() {
    setError('');
    setMessage('');
    try {
      const started = await requestJson<Omit<OpenPairing, 'deadline_ms'> & { ttl_s: number }>(
        '/api/v1/pairing/start',
        { method: 'POST', body: JSON.stringify({ role }) },
      );
      setNow(Date.now());
      setPairing({ ...started, deadline_ms: Date.now() + started.ttl_s * 1000 });
    } catch (reason) {
      fail(reason);
    }
  }

  /** Ends the pairing at the station, so that its PIN stops working (FR-NET-014). */
  async function cancelPairing() {
    setError('');
    try {
      await requestJson('/api/v1/pairing', { method: 'DELETE' });
      setPairing(null);
      setMessage(t('network.cancelled'));
    } catch (reason) {
      fail(reason);
    }
  }

  async function revoke(clientId: string) {
    setError('');
    try {
      await requestJson(`/api/v1/pairing/clients/${encodeURIComponent(clientId)}`, { method: 'DELETE' });
      await loadClients();
    } catch (reason) {
      fail(reason);
    }
  }

  const qrUrl = info?.qr_url ?? info?.urls[0];
  const addresses = info?.addresses ?? [];
  const qrHost = info?.qr_host ?? '';
  // FR-UI-008: the simple mode hides mDNS and the QR code host.
  const shows = useHiddenSettings(
    ['network.mdns', 'network.qr_host'],
    stored && info && { network: { mdns: stored.mdns, qr_host: info.qr_host ?? null } },
  );
  const qrHostListed = addresses.some((address) => address.host === qrHost);
  return (
    <section className="settings-band network-settings" aria-label={t('network.title')}>
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Network size={17} />
        </span>
        <div>
          <h2>{t('network.title')}</h2>
        </div>
      </div>
      {stored && (
        <div className="network-toggles">
          <label title={t('network.lanHelp')}>
            <input
              type="checkbox"
              data-setting-key="network.lan_enabled"
              aria-label={t('network.lan')}
              checked={stored.lan_enabled}
              onChange={(event) => toggle('lan_enabled', event.target.checked)}
            />
            {t('network.lan')}
            <small>{t('network.lanHelp')}</small>
          </label>
          <label title={t('network.mdnsHelp')} hidden={!shows('network.mdns')}>
            <input
              type="checkbox"
              data-setting-key="network.mdns"
              aria-label={t('network.mdns')}
              checked={stored.mdns}
              onChange={(event) => toggle('mdns', event.target.checked)}
            />
            {t('network.mdns')}
            <small>{t('network.mdnsHelp')}</small>
          </label>
        </div>
      )}
      {info?.restart_required && (
        <p className="network-notice" role="status" aria-label={t('network.restartLabel')}>
          {t('network.restart')}
        </p>
      )}
      {info && !info.lan_enabled && <p className="network-note">{t('network.lanOff')}</p>}
      {info?.mdns_state?.state === 'failed' && (
        <p className="network-note">{t('network.mdnsFailed', { error: info.mdns_state.error ?? '' })}</p>
      )}
      {info?.firewall && stored?.lan_enabled && (
        <div className="network-firewall" role="note" aria-label={t('network.firewall.label')}>
          <p>{t('network.firewall.text')}</p>
          <p className="network-note">{t('network.firewall.program', { program: info.firewall.program })}</p>
          <p className="network-note">{t('network.firewall.admin')}</p>
          <pre>
            <code>{info.firewall.commands.join('\n')}</code>
          </pre>
          <p className="network-note">{t('network.firewall.private')}</p>
          <HelpLink page="windows" label={t('network.firewall.help')} />
        </div>
      )}
      {info && info.urls.length > 0 && (
        <div className="network-urls">
          <div>
            <h3>{t('network.urls')}</h3>
            <ul>
              {info.urls.map((url) => (
                <li key={url}>
                  <a href={url}>{url}</a>
                </li>
              ))}
            </ul>
          </div>
          {info.qr_svg && qrUrl && (
            <img className="network-qr" src={svgSource(info.qr_svg)} alt={t('network.qr', { url: qrUrl })} />
          )}
        </div>
      )}
      {info && addresses.length > 0 && (
        <label className="network-qr-host" title={t('network.qrHostHelp')} hidden={!shows('network.qr_host')}>
          {t('network.qrHost')}
          <select
            data-setting-key="network.qr_host"
            aria-label={t('network.qrHost')}
            value={qrHost}
            onChange={(event) => selectQrHost(event.target.value)}
          >
            <option value="">{t('network.qrHostAuto', { url: info.urls[0] ?? '' })}</option>
            {addresses.map((address) => (
              <option key={address.url} value={address.host}>
                {address.interface
                  ? t('network.qrHostOption', { url: address.url, interface: address.interface })
                  : address.url}
              </option>
            ))}
            {qrHost && !qrHostListed && (
              <option value={qrHost}>{t('network.qrHostUnavailable', { host: qrHost })}</option>
            )}
          </select>
          <small>{t('network.qrHostHelp')}</small>
        </label>
      )}
      {info?.lan_enabled && info.qr_host && info.qr_host_available === false && (
        <p className="network-note" role="status" aria-label={t('network.qrHostMissingLabel')}>
          {t('network.qrHostMissing', { host: info.qr_host, url: qrUrl ?? '' })}
        </p>
      )}

      <h3>{t('network.addTitle')}</h3>
      <div className="network-add">
        <select
          aria-label={t('network.role')}
          value={role}
          onChange={(event) => setRole(event.target.value as PairedRole)}
        >
          <option value="viewer">{t('network.role.viewer')}</option>
          <option value="coach">{t('network.role.coach')}</option>
        </select>
        <button className="button button-secondary" type="button" onClick={() => void addDevice()}>
          <Plus size={15} /> {t('network.add')}
        </button>
      </div>
      {pairing && (
        <div className="network-pairing" role="group" aria-label={t('network.pairing')}>
          <img className="network-qr" src={svgSource(pairing.qr_svg)} alt={t('network.pairQr')} />
          <div>
            <p>{t('network.pairingFor', { role: pairing.role, url: pairing.qr_payload.split('#')[0] })}</p>
            <span className="network-pin" aria-label={t('network.pin')}>
              {pairing.pin}
            </span>
            <span className="network-left">
              {t('network.timeLeft')}{' '}
              <b aria-label={t('network.timeLeft')}>{formatLeft(pairing.deadline_ms - now)}</b>
            </span>
            <button className="button button-secondary" type="button" onClick={() => void cancelPairing()}>
              <X size={15} /> {t('network.cancel')}
            </button>
          </div>
        </div>
      )}
      {message && (
        <p className="network-note" role="status">
          {message}
        </p>
      )}

      <h3>{t('network.clients')}</h3>
      {clients.length === 0 ? (
        <p className="network-note">{t('network.noClients')}</p>
      ) : (
        <table className="network-clients">
          <thead>
            <tr>
              <th>{t('network.col.name')}</th>
              <th>{t('network.col.role')}</th>
              <th>{t('network.col.lastSeen')}</th>
              <th>{t('network.col.state')}</th>
              <th>{t('network.col.latency')}</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {clients.map((client) => (
              <tr key={client.client_id}>
                <td>{client.client_name}</td>
                <td>{client.role}</td>
                <td data-column="last-seen">
                  {client.last_seen_utc ? new Date(client.last_seen_utc).toLocaleString() : '—'}
                </td>
                <td>{client.connected ? t('network.connected') : t('network.offline')}</td>
                <td data-column="latency">{clientLatency(diagnostics, client.client_id)}</td>
                <td>
                  <button
                    className="button button-secondary"
                    type="button"
                    aria-label={t('network.revokeLabel', { name: client.client_name })}
                    onClick={() => void revoke(client.client_id)}
                  >
                    {t('network.revoke')}
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {(error || loadError) && (
        <div className="settings-warning" role="alert">
          {error || t('network.error', { message: loadError ?? '' })}
        </div>
      )}
    </section>
  );
}
